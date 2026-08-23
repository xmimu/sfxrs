//! The `eframe`/`egui` desktop application: parameter editing, presets,
//! waveform preview, and project/WAV file dialogs.

use std::{fs, path::Path, sync::Arc};

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, Key, Pos2, Sense, Slider, Stroke, vec2,
};
use rand::thread_rng;
use rfd::FileDialog;

use crate::{
    audio::{PreviewAudio, SAMPLE_RATE, export_wav, render_sound},
    params::{BitDepth, ExportSettings, SampleRate, SoundParams, Waveform},
    presets::{PresetCategory, generate, mutate_in_place, randomize_in_place},
    project::Project,
};

/// Launches the sfxrs desktop application. This is the sole entry point
/// called from `main.rs`.
pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "sfxrs",
        options,
        Box::new(|creation_context| {
            configure_cjk_fonts(&creation_context.egui_ctx);
            Ok(Box::new(SfxrApp::new()))
        }),
    )
}

struct SfxrApp {
    params: SoundParams,
    audio: Option<PreviewAudio>,
    status: String,
    waveform: Result<Vec<f32>, String>,
    waveform_dirty: bool,
    language: Language,
    export: ExportSettings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Language {
    Chinese,
    English,
}

fn tr(language: Language, zh: &'static str, en: &'static str) -> &'static str {
    match language {
        Language::Chinese => zh,
        Language::English => en,
    }
}

impl SfxrApp {
    fn new() -> Self {
        let waveform = waveform_for(SoundParams::default());
        match PreviewAudio::new() {
            Ok(audio) => Self {
                params: SoundParams::default(),
                audio: Some(audio),
                status: "就绪".into(),
                waveform,
                waveform_dirty: false,
                language: Language::Chinese,
                export: ExportSettings::default(),
            },
            Err(error) => Self {
                params: SoundParams::default(),
                audio: None,
                status: format!("音频预览不可用：{error}"),
                waveform,
                waveform_dirty: false,
                language: Language::Chinese,
                export: ExportSettings::default(),
            },
        }
    }

    fn mark_waveform_dirty(&mut self) {
        self.waveform_dirty = true;
    }

    fn refresh_waveform(&mut self) {
        self.waveform = waveform_for(self.params);
        self.waveform_dirty = false;
    }

    fn play(&mut self) {
        if let Some(audio) = &self.audio {
            match audio.play(self.params, self.export) {
                Ok(()) => self.status = tr(self.language, "正在预览", "Previewing").into(),
                Err(error) => {
                    self.status = format!(
                        "{}: {error}",
                        tr(self.language, "预览失败", "Preview failed")
                    )
                }
            }
        } else {
            self.status = tr(
                self.language,
                "音频设备不可用，仍可导出 WAV",
                "Audio preview is unavailable; WAV export remains available",
            )
            .into();
        }
    }

    fn save_project(&mut self) {
        let Some(path) = FileDialog::new()
            .add_filter(tr(self.language, "sfxrs 工程", "sfxrs project"), &["json"])
            .set_file_name("sound.sfxrs.json")
            .save_file()
        else {
            return;
        };
        let mut project = Project::new(self.params);
        project.export = self.export;
        match project.to_json_string() {
            Ok(json) => match fs::write(&path, json) {
                Ok(()) => {
                    self.status = format!(
                        "{}: {}",
                        tr(self.language, "已保存工程", "Project saved"),
                        path.display()
                    )
                }
                Err(error) => {
                    self.status = format!(
                        "{}: {error}",
                        tr(self.language, "保存工程失败", "Could not save project")
                    )
                }
            },
            Err(error) => {
                self.status = format!(
                    "{}: {error}",
                    tr(self.language, "保存工程失败", "Could not save project")
                )
            }
        }
    }

    fn load_project(&mut self) {
        let Some(path) = FileDialog::new()
            .add_filter(tr(self.language, "sfxrs 工程", "sfxrs project"), &["json"])
            .pick_file()
        else {
            return;
        };
        let result = fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|json| Project::from_json_str(&json).map_err(|error| error.to_string()));
        match result {
            Ok(project) => {
                self.params = project.sound;
                self.export = project.export;
                self.mark_waveform_dirty();
                self.status = format!(
                    "{}: {}",
                    tr(self.language, "已加载工程", "Project loaded"),
                    path.display()
                );
            }
            Err(error) => {
                self.status = format!(
                    "{}: {error}",
                    tr(self.language, "加载工程失败", "Could not load project")
                )
            }
        }
    }

    fn save_wav(&mut self) {
        let Some(path) = FileDialog::new()
            .add_filter(tr(self.language, "WAV 音频", "WAV audio"), &["wav"])
            .set_file_name("sound.wav")
            .save_file()
        else {
            return;
        };
        match export_wav(self.params, self.export, &path) {
            Ok(frames) => {
                self.status = format!(
                    "{} ({frames} {}): {}",
                    tr(self.language, "已导出 WAV", "WAV exported"),
                    tr(self.language, "帧", "frames"),
                    path.display()
                )
            }
            Err(error) => {
                self.status = format!(
                    "{}: {error}",
                    tr(self.language, "导出 WAV 失败", "Could not export WAV")
                )
            }
        }
    }
}

impl eframe::App for SfxrApp {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if ctx.input(|input| input.key_pressed(Key::Space) || input.key_pressed(Key::Enter)) {
            self.play();
        }

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("sfxrs");
                ui.label(tr(
                    self.language,
                    "Rust 音效生成器",
                    "Rust sound-effect generator",
                ));
                let previous_volume = self.params.sound_vol;
                volume(
                    ui,
                    tr(self.language, "音量", "Volume"),
                    &mut self.params.sound_vol,
                );
                if self.params.sound_vol != previous_volume {
                    self.mark_waveform_dirty();
                }
                ui.separator();
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let language_changed = ui
                        .selectable_value(&mut self.language, Language::English, "English")
                        .changed()
                        || ui
                            .selectable_value(&mut self.language, Language::Chinese, "中文")
                            .changed();
                    if language_changed {
                        self.status = tr(self.language, "就绪", "Ready").into();
                    }
                });
            });
        });

        egui::SidePanel::left("generators")
            .min_width(150.0)
            .show(ctx, |ui| {
                ui.heading(tr(self.language, "生成器", "Generator"));
                for category in PresetCategory::ALL {
                    if ui.button(preset_name(self.language, category)).clicked() {
                        let sound_vol = self.params.sound_vol;
                        self.params = generate(category, &mut thread_rng());
                        self.params.sound_vol = sound_vol;
                        self.mark_waveform_dirty();
                        self.play();
                    }
                }
                ui.separator();
                if ui
                    .button(tr(self.language, "随机化", "Randomize"))
                    .clicked()
                {
                    randomize_in_place(&mut self.params, &mut thread_rng());
                    self.mark_waveform_dirty();
                    self.play();
                }
                if ui.button(tr(self.language, "轻微变异", "Mutate")).clicked() {
                    mutate_in_place(&mut self.params, &mut thread_rng());
                    self.mark_waveform_dirty();
                    self.play();
                }
                if ui.button(tr(self.language, "重置", "Reset")).clicked() {
                    self.params = SoundParams::default();
                    self.mark_waveform_dirty();
                }
                ui.separator();
                if ui
                    .button(tr(self.language, "播放 [Space]", "Play [Space]"))
                    .clicked()
                {
                    self.play();
                }
                if ui
                    .button(tr(self.language, "加载工程", "Load project"))
                    .clicked()
                {
                    self.load_project();
                }
                if ui
                    .button(tr(self.language, "保存工程", "Save project"))
                    .clicked()
                {
                    self.save_project();
                }
                if ui
                    .button(tr(self.language, "导出 WAV", "Export WAV"))
                    .clicked()
                {
                    self.save_wav();
                }
                ui.separator();
                ui.label(tr(self.language, "导出格式", "Export format"));
                format_controls(ui, "export", &mut self.export);
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(tr(self.language, "波形", "Waveform"));
                waveform_view(ui, &self.waveform, self.language);
                ui.horizontal(|ui| {
                    for waveform in Waveform::ALL {
                        ui.selectable_value(
                            &mut self.params.waveform,
                            waveform,
                            waveform_name(self.language, waveform),
                        );
                    }
                });
                ui.add_space(8.0);
                let params_before = self.params;
                ui.columns(2, |columns| {
                    parameter_groups(&mut columns[0], &mut self.params, true, self.language);
                    parameter_groups(&mut columns[1], &mut self.params, false, self.language);
                });
                if self.params != params_before {
                    self.mark_waveform_dirty();
                }
            });
        });

        if self.waveform_dirty {
            self.refresh_waveform();
            ctx.request_repaint();
        }
    }
}

fn format_controls(ui: &mut egui::Ui, id: &str, settings: &mut ExportSettings) {
    egui::ComboBox::from_id_salt(format!("{id}-sample-rate"))
        .selected_text(format!("{} Hz", settings.sample_rate.as_u32()))
        .show_ui(ui, |ui| {
            for rate in SampleRate::ALL {
                ui.selectable_value(
                    &mut settings.sample_rate,
                    rate,
                    format!("{} Hz", rate.as_u32()),
                );
            }
        });
    egui::ComboBox::from_id_salt(format!("{id}-bit-depth"))
        .selected_text(format!("{}-bit PCM", settings.bit_depth.as_u16()))
        .show_ui(ui, |ui| {
            for depth in BitDepth::ALL {
                ui.selectable_value(
                    &mut settings.bit_depth,
                    depth,
                    format!("{}-bit PCM", depth.as_u16()),
                );
            }
        });
}
fn waveform_for(params: SoundParams) -> Result<Vec<f32>, String> {
    render_sound(params).map_err(|error| error.to_string())
}

fn waveform_view(ui: &mut egui::Ui, waveform: &Result<Vec<f32>, String>, language: Language) {
    let desired_size = vec2(ui.available_width(), 180.0);
    let (response, painter) = ui.allocate_painter(desired_size, Sense::hover());
    let rect = response.rect;
    painter.rect_filled(rect, 4.0, Color32::from_gray(24));

    let baseline = rect.center().y;
    painter.line_segment(
        [
            Pos2::new(rect.left(), baseline),
            Pos2::new(rect.right(), baseline),
        ],
        Stroke::new(1.0_f32, Color32::from_gray(100)),
    );
    for fraction in [0.25, 0.5, 0.75] {
        let x = egui::lerp(rect.left()..=rect.right(), fraction);
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0_f32, Color32::from_gray(55)),
        );
    }

    match waveform {
        Ok(samples) if !samples.is_empty() => {
            let bucket_count = rect.width().max(1.0) as usize;
            let amplitude = rect.height() * 0.45;
            for bucket in 0..bucket_count {
                let start = bucket * samples.len() / bucket_count;
                let end = ((bucket + 1) * samples.len() / bucket_count).max(start + 1);
                let end = end.min(samples.len());
                let (minimum, maximum) = samples[start..end]
                    .iter()
                    .fold((1.0_f32, -1.0_f32), |(min, max), sample| {
                        (min.min(*sample), max.max(*sample))
                    });
                let x = rect.left() + bucket as f32;
                painter.line_segment(
                    [
                        Pos2::new(x, baseline - maximum * amplitude),
                        Pos2::new(x, baseline - minimum * amplitude),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgb(103, 194, 255)),
                );
            }
            let duration = samples.len() as f32 / SAMPLE_RATE as f32;
            painter.text(
                rect.left_top() + vec2(8.0, 8.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "{} {duration:.2} · {} {}",
                    tr(language, "时长", "Duration"),
                    samples.len(),
                    tr(language, "采样", "samples")
                ),
                egui::TextStyle::Small.resolve(ui.style()),
                Color32::LIGHT_GRAY,
            );
        }
        Ok(_) => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                tr(language, "没有可显示的波形", "No waveform to display"),
                egui::TextStyle::Body.resolve(ui.style()),
                Color32::LIGHT_GRAY,
            );
        }
        Err(error) => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!(
                    "{}: {error}",
                    tr(language, "波形渲染失败", "Waveform rendering failed")
                ),
                egui::TextStyle::Body.resolve(ui.style()),
                Color32::LIGHT_RED,
            );
        }
    }
}

fn parameter_groups(
    ui: &mut egui::Ui,
    params: &mut SoundParams,
    left_column: bool,
    language: Language,
) {
    if left_column {
        ui.heading(tr(language, "包络", "Envelope"));
        unipolar(
            ui,
            tr(language, "起音时间", "Attack"),
            &mut params.env_attack,
        );
        unipolar(
            ui,
            tr(language, "延续时间", "Sustain"),
            &mut params.env_sustain,
        );
        unipolar(
            ui,
            tr(language, "延续冲击", "Sustain punch"),
            &mut params.env_punch,
        );
        unipolar(ui, tr(language, "衰减时间", "Decay"), &mut params.env_decay);

        ui.separator();
        ui.heading(tr(language, "音高", "Pitch"));
        unipolar(
            ui,
            tr(language, "起始频率", "Start frequency"),
            &mut params.base_freq,
        );
        unipolar(
            ui,
            tr(language, "最低频率", "Min frequency"),
            &mut params.freq_limit,
        );
        bipolar(ui, tr(language, "滑音", "Slide"), &mut params.freq_ramp);
        bipolar(
            ui,
            tr(language, "滑音变化", "Delta slide"),
            &mut params.freq_dramp,
        );
        unipolar(
            ui,
            tr(language, "颤音深度", "Vibrato depth"),
            &mut params.vib_strength,
        );
        unipolar(
            ui,
            tr(language, "颤音速度", "Vibrato speed"),
            &mut params.vib_speed,
        );
        unipolar(
            ui,
            tr(language, "颤音延迟（原版未使用）", "Vibrato delay (unused)"),
            &mut params.vib_delay,
        );
        bipolar(
            ui,
            tr(language, "音高变化量", "Change amount"),
            &mut params.arp_mod,
        );
        unipolar(
            ui,
            tr(language, "音高变化速度", "Change speed"),
            &mut params.arp_speed,
        );
    } else {
        ui.heading(tr(language, "波形与效果", "Waveform and effects"));
        ui.add_enabled_ui(params.waveform == Waveform::Square, |ui| {
            unipolar(
                ui,
                tr(language, "方波占空比", "Square duty"),
                &mut params.duty,
            );
            bipolar(
                ui,
                tr(language, "占空比扫描", "Duty sweep"),
                &mut params.duty_ramp,
            );
        });
        unipolar(
            ui,
            tr(language, "重复速度", "Repeat speed"),
            &mut params.repeat_speed,
        );
        bipolar(
            ui,
            tr(language, "相位器偏移", "Phaser offset"),
            &mut params.pha_offset,
        );
        bipolar(
            ui,
            tr(language, "相位器扫描", "Phaser sweep"),
            &mut params.pha_ramp,
        );

        ui.separator();
        ui.heading(tr(language, "滤波器", "Filters"));
        ui.checkbox(
            &mut params.filter_on,
            tr(language, "启用滤波器", "Enable filters"),
        );
        unipolar(
            ui,
            tr(language, "低通截止", "LP cutoff"),
            &mut params.lpf_freq,
        );
        bipolar(
            ui,
            tr(language, "低通截止扫描", "LP cutoff sweep"),
            &mut params.lpf_ramp,
        );
        unipolar(
            ui,
            tr(language, "低通共振", "LP resonance"),
            &mut params.lpf_resonance,
        );
        unipolar(
            ui,
            tr(language, "高通截止", "HP cutoff"),
            &mut params.hpf_freq,
        );
        bipolar(
            ui,
            tr(language, "高通截止扫描", "HP cutoff sweep"),
            &mut params.hpf_ramp,
        );
    }
}

fn unipolar(ui: &mut egui::Ui, label: &str, value: &mut f32) {
    ui.add(
        Slider::new(value, 0.0..=1.0)
            .text(label)
            .clamping(egui::SliderClamping::Always),
    );
}

fn volume(ui: &mut egui::Ui, label: &str, value: &mut f32) {
    let mut percent = *value * 100.0;
    if ui
        .add(
            Slider::new(&mut percent, 0.0..=100.0)
                .text(label)
                .suffix("%")
                .clamping(egui::SliderClamping::Always),
        )
        .changed()
    {
        *value = percent / 100.0;
    }
}

fn bipolar(ui: &mut egui::Ui, label: &str, value: &mut f32) {
    ui.add(
        Slider::new(value, -1.0..=1.0)
            .text(label)
            .clamping(egui::SliderClamping::Always),
    );
}

fn configure_cjk_fonts(context: &egui::Context) {
    let font_path = [
        "/Library/Fonts/Arial Unicode.ttf",
        "/System/Library/Fonts/STHeiti Light.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    ]
    .iter()
    .map(Path::new)
    .find(|path| path.is_file());

    let Some(path) = font_path else {
        eprintln!("未找到 CJK 系统字体；界面中的中文可能无法显示");
        return;
    };
    let Ok(font) = fs::read(path) else {
        eprintln!("无法读取 CJK 系统字体：{}", path.display());
        return;
    };

    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("system-cjk".into(), Arc::new(FontData::from_owned(font)));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        if let Some(fallbacks) = fonts.families.get_mut(&family) {
            fallbacks.push("system-cjk".into());
        }
    }
    context.set_fonts(fonts);
}

fn waveform_name(language: Language, waveform: Waveform) -> &'static str {
    match (language, waveform) {
        (Language::Chinese, Waveform::Square) => "方波",
        (Language::Chinese, Waveform::Sawtooth) => "锯齿波",
        (Language::Chinese, Waveform::Sine) => "正弦波",
        (Language::Chinese, Waveform::Noise) => "噪声",
        (_, Waveform::Square) => "Square",
        (_, Waveform::Sawtooth) => "Sawtooth",
        (_, Waveform::Sine) => "Sine",
        (_, Waveform::Noise) => "Noise",
    }
}

fn preset_name(language: Language, category: PresetCategory) -> &'static str {
    match (language, category) {
        (Language::Chinese, PresetCategory::PickupCoin) => "拾取 / 硬币",
        (Language::Chinese, PresetCategory::LaserShoot) => "激光 / 射击",
        (Language::Chinese, PresetCategory::Explosion) => "爆炸",
        (Language::Chinese, PresetCategory::Powerup) => "能力提升",
        (Language::Chinese, PresetCategory::HitHurt) => "命中 / 受伤",
        (Language::Chinese, PresetCategory::Jump) => "跳跃",
        (Language::Chinese, PresetCategory::BlipSelect) => "提示 / 选择",
        (_, PresetCategory::PickupCoin) => "Pickup / Coin",
        (_, PresetCategory::LaserShoot) => "Laser / Shoot",
        (_, PresetCategory::Explosion) => "Explosion",
        (_, PresetCategory::Powerup) => "Powerup",
        (_, PresetCategory::HitHurt) => "Hit / Hurt",
        (_, PresetCategory::Jump) => "Jump",
        (_, PresetCategory::BlipSelect) => "Blip / Select",
    }
}
