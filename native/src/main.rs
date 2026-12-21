#[cfg(feature = "desktop")]
mod desktop;
mod engine;
mod profile;
use engine::Engine;
use profile::Profile;
mod smoke;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--smoke") {
        smoke::run();
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--check-cores") {
        for e in [Engine::Xray, Engine::Sing] {
            for k in [4, 5, 6, 10] {
                let mut p = Profile::demo(k);
                if matches!(k, 4 | 10) {
                    p.user = "test".into();
                    p.password = "test".into();
                }
                println!("{} / {}", e.name(), p.protocol());
                if let Err(msg) = e.check(&p, 17808) {
                    eprintln!("{msg}");
                    std::process::exit(1)
                }
            }
        }
        return;
    }
    #[cfg(feature = "desktop")]
    desktop::run();
}
