//! Point d'entrée de l'application desktop.

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 840.0])
            .with_title("CAO fonctionnelle"),
        ..Default::default()
    };
    eframe::run_native(
        "CAO fonctionnelle",
        options,
        Box::new(|_contexte| Ok(Box::new(cao_desktop::Application::nouveau()))),
    )
}
