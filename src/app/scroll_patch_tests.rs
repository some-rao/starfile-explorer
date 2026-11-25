    //! `vendor/egui` kaydırma yamasının uygulamadan görünen sözleşmesi: hangi
    //! delta pan sayılır, pan parmağı birebir izler mi, çark dişi çark mı kalır.
    //! egui sürümü yükseltilip yama yeniden uygulanırken bu testler kırılırsa
    //! kaydırma davranışı yanlış taşınmış demektir.

    use egui::{vec2, Event, InputState, Modifiers, MouseWheelUnit, RawInput, Vec2};

    use super::merge_split_panes;

    fn options() -> egui::Options {
        // `Options` has crate-private fields, so no struct-update syntax here.
        let mut o = egui::Options::default();
        o.touchpad_line_scroll_speed = 28.0;
        o
    }

    fn pass(
        state: InputState,
        unit: MouseWheelUnit,
        dy: f32,
        options: &egui::Options,
    ) -> InputState {
        let raw = RawInput {
            time: Some(0.016),
            events: vec![Event::MouseWheel {
                unit,
                delta: vec2(0.0, dy),
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        state.begin_pass(raw, false, 1.0, options)
    }

    /// Kesirli "line" = hassas dokunmatik yüzey; bir satır = 28 pt.
    #[test]
    fn fractional_wheel_line_pans_one_to_one() {
        let o = options();
        let s = pass(InputState::default(), MouseWheelUnit::Line, -0.5, &o);
        assert_eq!(s.pan_delta(), vec2(0.0, -14.0));
        // Aynı karede uygulanır: parmağın gerisinde birikim kalmaz.
        assert_eq!(s.smooth_scroll_delta, vec2(0.0, -14.0));
    }

    /// Piksel deltası bildiren sürücü de pan sayılır (çark dişi gibi sıçramaz).
    #[test]
    fn pixel_deltas_pan_one_to_one() {
        let o = options();
        let s = pass(InputState::default(), MouseWheelUnit::Point, 6.0, &o);
        assert_eq!(s.pan_delta(), vec2(0.0, 6.0));
        assert_eq!(s.smooth_scroll_delta, vec2(0.0, 6.0));
    }

    /// Tam sayı "line" = gerçek çark dişi: 28 pt birkaç karede süzülür.
    #[test]
    fn whole_wheel_notch_still_drains() {
        let o = options();
        let s = pass(InputState::default(), MouseWheelUnit::Line, -1.0, &o);
        assert_eq!(s.pan_delta(), Vec2::ZERO);
        assert!(s.smooth_scroll_delta.y < 0.0 && s.smooth_scroll_delta.y > -28.0);
    }

    /// Zamanı ilerleyen kare: momentum/kalkış kapısı ancak gerçek aralıklarla
    /// çalışır (`time` sabit kalırsa `quiet` hiç true olmaz).
    fn pass_at(
        state: InputState,
        t: f64,
        deltas: &[(MouseWheelUnit, f32)],
        options: &egui::Options,
    ) -> InputState {
        let events = deltas
            .iter()
            .map(|(unit, dy)| Event::MouseWheel {
                unit: *unit,
                delta: vec2(0.0, *dy),
                modifiers: Modifiers::NONE,
            })
            .collect();
        let raw = RawInput {
            time: Some(t),
            events,
            ..Default::default()
        };
        state.begin_pass(raw, false, 1.0, options)
    }

    /// Savurmanın hızı kalkışta korunur: parmak yavaşlayıp kalktığında son
    /// birkaç küçük bildirim alçak geçiren süzgeci aşağı çekiyordu, bu yüzden
    /// süzülme savurmanın çok altında kalıyordu.
    #[test]
    fn fling_release_keeps_flick_speed() {
        let o = options();
        let mut s = InputState::default();
        let mut t = 0.0;
        // 10 kare boyunca 30 pt/kare ≈ 1800 pt/s savurma.
        for _ in 0..10 {
            t += 1.0 / 60.0;
            s = pass_at(s, t, &[(MouseWheelUnit::Point, -30.0)], &o);
        }
        t += 0.05; // parmak kalktı: sessizlik kapısı aşıldı
        s = pass_at(s, t, &[], &o);
        let velocity = s.pan_velocity();
        assert!(
            velocity.y < -1500.0,
            "kalkış hızı savurmayı korumalı, bulunan {velocity:?}"
        );
        // Süzülme gerçekten uygulanıyor (bu karede içerik hareket eder).
        assert!(s.smooth_scroll_delta.y < -10.0);
    }

    /// Yavaşlayan kuyruk kalkış hızını gömmemeli: pencere son 80 ms'e bakar.
    #[test]
    fn decelerating_tail_still_coasts() {
        let o = options();
        let mut s = InputState::default();
        let mut t = 0.0;
        for _ in 0..8 {
            t += 1.0 / 60.0;
            s = pass_at(s, t, &[(MouseWheelUnit::Point, -30.0)], &o);
        }
        for _ in 0..3 {
            t += 1.0 / 60.0;
            s = pass_at(s, t, &[(MouseWheelUnit::Point, -6.0)], &o);
        }
        let pre_lift = s.pan_velocity();
        t += 0.05;
        s = pass_at(s, t, &[], &o);
        let velocity = s.pan_velocity();
        assert!(
            velocity.y < pre_lift.y,
            "pencere tahmini alçak geçirenden yüksek olmalı (önce {pre_lift:?}, sonra {velocity:?})"
        );
        assert!(velocity.y < -700.0, "süzülme belirgin olmalı: {velocity:?}");
        assert!(s.smooth_scroll_delta.y < -5.0);
    }

    /// Yön asimetrisi regresyonu: hız yalnızca -y ise `max_elem()` 0 döndürüyor
    /// ve `COAST_STOP` kontrolü hızı her karede sıfırlıyordu — süzülme aşağı
    /// kaydırmada tümden kayboluyor, yukarı kaydırmada çalışıyordu.
    #[test]
    fn coast_works_in_both_directions() {
        let o = options();
        for sign in [-1.0_f32, 1.0] {
            let mut s = InputState::default();
            let mut t = 0.0;
            for _ in 0..10 {
                t += 1.0 / 60.0;
                s = pass_at(s, t, &[(MouseWheelUnit::Point, 30.0 * sign)], &o);
            }
            t += 0.05;
            s = pass_at(s, t, &[], &o);
            let velocity = s.pan_velocity();
            assert!(
                velocity.y * sign > 1500.0,
                "yön {sign}: kalkış hızı {velocity:?}"
            );
            assert!(
                s.smooth_scroll_delta.y * sign > 10.0,
                "yön {sign}: süzülme yok, delta {:?}",
                s.smooth_scroll_delta
            );
        }
    }

    /// Bir karede gelen tüm pan bildirimleri aynı karede uygulanır: yığın
    /// (geç kalan kare) da 1:1 kalır, parmağın gerisinde birikim bırakmaz.
    #[test]
    fn bursted_pan_reports_apply_in_one_frame() {
        let o = options();
        let s = pass_at(
            InputState::default(),
            0.016,
            &[
                (MouseWheelUnit::Point, -10.0),
                (MouseWheelUnit::Point, -10.0),
            ],
            &o,
        );
        assert_eq!(s.pan_delta(), vec2(0.0, -20.0));
        assert_eq!(s.smooth_scroll_delta, vec2(0.0, -20.0));
    }

    /// Bölünmüş görünümde iki bölme **ayrı** kaydırma alanlarına sahip olmalı.
    /// egui kardeş `Ui`'lere aynı `ui.id()` verdiği için bölmeler `push_id` ile
    /// ayrıştırılır; bu test o sözleşmeyi korur (aksi hâlde iki bölme aynı kaydırma
    /// konumunu paylaşır ve hata ayıklamada kırmızı çerçeve çizilir).
    #[test]
    fn split_panes_have_independent_scroll_areas() {
        let ctx = egui::Context::default();
        let mut ids: Vec<egui::Id> = Vec::new();
        for _ in 0..2 {
            ids.clear();
            let raw = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal_top(|ui| {
                        for pane in [0u8, 1] {
                            ui.allocate_ui_with_layout(
                                egui::vec2(500.0, 600.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.push_id(("pane", pane), |ui| {
                                        let out = egui::ScrollArea::vertical().show(ui, |ui| {
                                            ui.label("x");
                                        });
                                        ids.push(out.id);
                                    });
                                },
                            );
                        }
                    });
                });
            });
        }
        assert_ne!(ids[0], ids[1], "iki bölme aynı kaydırma alanını paylaşıyor");
    }

    fn clash_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
        fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(t) => {
                    let s = t.galley.text().to_owned();
                    if s.contains("use of") {
                        out.push(s);
                    }
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        walk(s, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for c in shapes {
            walk(&c.shape, &mut out);
        }
        out
    }

    /// Kırmızı çerçeve, aynı egui kimliğinin iki kez kullanılmasıdır. Bölünmüş
    /// görünümde iki bölme aynı karede çizildiği için hiçbir kimlik çakışmamalı.
    #[test]
    fn split_panes_draw_without_id_clashes() {
        let ctx = egui::Context::default();
        let mut clashes = Vec::new();
        for _ in 0..3 {
            let raw = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            };
            let out = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal_top(|ui| {
                        for pane in [0u8, 1] {
                            ui.allocate_ui_with_layout(
                                egui::vec2(500.0, 600.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.push_id(("pane", pane), |ui| {
                                        egui::ScrollArea::vertical()
                                            .id_salt(("grid_scroll", pane))
                                            .show(ui, |ui| {
                                                for i in 0..40 {
                                                    ui.label(format!("row {i}"));
                                                }
                                            });
                                        ui.group(|ui| {
                                            ui.label("alt bilgi");
                                        });
                                    });
                                },
                            );
                        }
                    });
                });
            });
            clashes = clash_texts(&out.shapes);
            if !clashes.is_empty() {
                break;
            }
        }
        assert!(
            clashes.is_empty(),
            "bölmelerde kimlik çakışması: {clashes:?}"
        );
    }

    /// Bölünmüş görünüm kapatılırken odaklı bölme ana görünüm olarak kalmalı.
    /// Odak sağdayken eski kod önce ikinci bölmeyi boşaltıp sonra takas ediyordu:
    /// `tabs` boş kalıyor ve uygulama sonraki karede çöküyordu.
    #[test]
    fn closing_split_keeps_focused_tabs() {
        let a = || crate::tab::Tab::new_lazy(std::path::PathBuf::from("C:\\A"));
        let b = || crate::tab::Tab::new_lazy(std::path::PathBuf::from("C:\\B"));

        // Odak solda: sol küme ana görünüm olur.
        let (tabs, active) = merge_split_panes(vec![a()], 0, vec![b()], 0, 0);
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].path.to_string_lossy(), "C:\\A");
        assert_eq!(active, 0);

        // Odak sağda: sağdaki küme ana görünüm olur.
        let (tabs, active) = merge_split_panes(vec![a()], 0, vec![b()], 0, 1);
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].path.to_string_lossy(), "C:\\B");
        assert_eq!(active, 0);

        // Sağ bölme boşsa sol küme korunur (çökme senaryosu).
        let (tabs, _) = merge_split_panes(vec![a()], 0, Vec::new(), 0, 1);
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].path.to_string_lossy(), "C:\\A");

        // `active` sınır dışında kalırsa kırpılır.
        let (tabs, active) = merge_split_panes(vec![a(), a()], 7, vec![b()], 0, 0);
        assert_eq!(active, 1);
        assert_eq!(tabs.len(), 2);
    }
