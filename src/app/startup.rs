//! Startup helpers: clock, update checker, initial tabs, and prefetch.

use crate::app::*;

pub(crate) fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Yeni sürümü açılıştan biraz sonra, saatte bir ve dönen kanala sinyal gelince
/// (pencere yeniden açılınca) denetler. Açılış ve yeniden açılış damgayı yok sayar,
/// böylece bir saatlik bekleme yeni sürümü geciktirmez. `auto_update` kapalıysa
/// yalnızca bildirir, kurmaz. `None` ise (başka bir süreç zaten bakıyorsa) denetlemez.
pub(crate) fn spawn_update_checker(
    auto_update: Option<Arc<AtomicBool>>,
    last_check: Arc<AtomicU64>,
    ctx: egui::Context,
) -> (
    std::sync::mpsc::Receiver<crate::update::Found>,
    std::sync::mpsc::Sender<()>,
) {
    let (tx, rx) = std::sync::mpsc::channel();
    let (wake_tx, wake_rx) = std::sync::mpsc::channel::<()>();
    let Some(auto_update) = auto_update.filter(|_| crate::update::enabled()) else {
        return (rx, wake_tx);
    };
    std::thread::spawn(move || {
        crate::update::remove_old();
        // Açılışla yarışmasın
        std::thread::sleep(Duration::from_secs(15));
        let mut told = None;
        // İlk tur açılış denetimidir: kayıtlı damga bir saat önce olsa bile bak.
        let mut force = true;
        // Ağ hatasında bir saat beklemek yerine beş dakika sonra yeniden dene.
        const RETRY_AFTER_FAILURE: u64 = 300;
        let mut retry_at = 0u64;
        loop {
            let now = unix_now();
            let last = last_check.load(Relaxed);
            let due = force
                || if retry_at > 0 {
                    now >= retry_at
                } else {
                    // Saat geri alındıysa da denetle
                    now < last || now - last >= UPDATE_INTERVAL
                };
            if due {
                match crate::update::check(auto_update.load(Relaxed)) {
                    Ok(Some(crate::update::Found::Installed(v))) => {
                        if !fsutil::jobs_running() && win::take_parked() {
                            crate::update::launch_hidden();
                            std::process::exit(0);
                        }
                        let _ = tx.send(crate::update::Found::Installed(v));
                        ctx.request_repaint();
                        return;
                    }
                    Ok(Some(crate::update::Found::Available(v, url))) => {
                        last_check.store(now, Relaxed);
                        retry_at = 0;
                        if told.as_ref() != Some(&v) {
                            told = Some(v.clone());
                            let _ = tx.send(crate::update::Found::Available(v, url));
                            ctx.request_repaint();
                        }
                    }
                    Ok(None) => {
                        last_check.store(now, Relaxed);
                        retry_at = 0;
                    }
                    Err(e) => {
                        crate::log_warn!("update: check failed: {e}");
                        retry_at = now + RETRY_AFTER_FAILURE;
                    }
                }
            }
            let wait = if retry_at > 0 {
                retry_at.saturating_sub(unix_now())
            } else {
                (last_check.load(Relaxed) + UPDATE_INTERVAL)
                    .saturating_sub(unix_now())
                    .min(UPDATE_INTERVAL)
            };
            // Bütün kopyalar aynı dakikada sormasın diye 10 dakikaya kadar rastgele kaydır.
            // Hata sonrası kısa tekrar denemeyi geciktirme.
            use std::hash::BuildHasher;
            let jitter = if retry_at > 0 {
                0
            } else {
                std::collections::hash_map::RandomState::new().hash_one(now) % 600
            };
            match wake_rx.recv_timeout(Duration::from_secs(wait + jitter)) {
                // Pencere yeniden açıldı: damgayı beklemeden denetle.
                Ok(()) => force = true,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => force = false,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    (rx, wake_tx)
}

/// Açılacak sekmeler ve etkin olanın sırası
pub(crate) fn startup_tabs(cfg: &Config, start: Option<PathBuf>) -> (Vec<PathBuf>, usize) {
    // Bir klasörle başlatıldıysa (ör. "Birlikte aç", Ctrl+N) yalnızca onu aç
    if let Some(s) = start.filter(|p| crate::tab::is_virtual(p) || p.is_dir()) {
        return (vec![s], 0);
    }
    let paths: Vec<PathBuf> = cfg
        .tabs
        .iter()
        .filter(|p| crate::tab::is_virtual(p) || p.is_dir())
        .cloned()
        .collect();
    if paths.is_empty() {
        return (vec![PathBuf::new()], 0); // Giriş
    }
    let active = cfg.active.min(paths.len() - 1);
    (paths, active)
}

/// Pencere ve GPU sürücüsü hazırlanırken (~200 ms) ilk ekranı hazırlar: açılış klasörünü
/// okur, ikon iş parçacıklarını başlatır ve ilk görünecek öğelerin ikon/küçük resimlerini
/// arayüzün isteyeceği boyut ve türde önceden üretir.
pub fn prefetch_startup(start: Option<PathBuf>) {
    crate::images::start();
    let cfg = load_config();
    let (paths, active) = startup_tabs(&cfg, start);
    let dir = paths
        .get(active)
        .filter(|p| !crate::tab::is_virtual(p))
        .map(|p| normalize(p));
    if let Some(d) = &dir {
        fsutil::prefetch(d.clone());
    }
    let mut level = cfg.view_level.min(VIEW_LEVELS.len() - 1);
    let group = match &dir {
        Some(d) if cfg.grouped.contains(d) => GroupMode::Date,
        Some(d) if cfg.ungrouped.contains(d) => GroupMode::None,
        _ => GroupMode::Smart,
    };
    let (mut sort, mut asc, mut show_hidden) = (cfg.sort, cfg.asc, cfg.show_hidden);
    // Klasörün kendi görünümü varsa ilk kare de onu kullanır (App::sync_folder_view
    // ile aynı kurallar); yoksa ilk karede yanlış düzen parlaması olurdu.
    if cfg.remember_views {
        if let Some(fv) = dir
            .as_ref()
            .and_then(|d| App::folder_key(d))
            .and_then(|k| cfg.folder_views.get(&k))
        {
            if let Some(v) = fv.view_level {
                level = v.min(VIEW_LEVELS.len() - 1);
            }
            if let Some(v) = fv.sort {
                sort = v;
            }
            if let Some(v) = fv.asc {
                asc = v;
            }
            if let Some(v) = fv.show_hidden {
                show_hidden = v;
            }
        }
    }
    std::thread::spawn(move || {
        let scale = shell::system_scale();
        let px = |logical: f32| px_bucket(logical * scale);
        let mut reqs = Vec::new();
        // İlk ekrandaki öğeler, arayüzdeki sırayla (rebuild_view ile aynı kurallar)
        if let Some(dir) = &dir {
            let mut entries: Vec<Entry> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|de| {
                    de.metadata()
                        .ok()
                        .map(|md| Entry::from_metadata(de.path(), &md))
                })
                .filter(|e| show_hidden || !e.hidden)
                .collect();
            entries.sort_by(|a, b| fsutil::compare(a, b, sort, asc));
            // Akıllı gruplamada ek sıralama gerekmez: `compare` klasörleri önce
            // tutar. Tarih gruplaması ilk ekranla aynı sırayı üretmeli.
            if group == GroupMode::Date {
                let now = chrono::Local::now();
                entries.sort_by_key(|e| fsutil::date_group(e.modified, now));
            }
            let mut seen = std::collections::HashSet::new();
            for e in entries.iter().take(60) {
                let (p, icon_only) = if level == 0 {
                    (px(18.0), true)
                } else {
                    (
                        px(VIEW_LEVELS[level].0 as f32),
                        e.is_dir || !fsutil::has_thumbnail(&e.ext),
                    )
                };
                let key = if icon_only {
                    icon_key(&e.path, e.is_dir, &e.ext, p, e.plain_dir)
                } else {
                    format!("t{p}:{}", e.path.display())
                };
                if seen.insert(key) {
                    reqs.push((e.path.clone(), p, icon_only));
                }
            }
        }
        // Gezinti bölmesi ve sekme şeridi
        let small = px(16.0);
        for p in known_folders()
            .into_iter()
            .map(|(_, _, p)| p)
            .chain(paths.iter().map(|p| App::loc_icon(p)))
        {
            reqs.push((p, small, true));
        }
        crate::images::prefetch(reqs);
    });
}
