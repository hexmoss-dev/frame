//! Frame: a picture at a time, and the others in its folder a key or a
//! swipe away.

mod app;
mod decoded;
mod details;
mod edit;
mod folder;
mod i18n;
mod openers;
mod orientation;
mod zoom;

use std::process::ExitCode;

use meridian_toolkit::{About, OpenTarget, Program};

use crate::app::{Frame, Message};

pub(crate) const ID: &str = "org.hexmoss.Frame";

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing_subscriber::filter::LevelFilter::WARN.into())
                .from_env_lossy(),
        )
        .with_writer(std::io::stderr)
        .init();
    Program::new(ID)
        .name(tr!("app-title"))
        .size(960, 680)
        .min_size(360, 300)
        .about(app_about())
        .on_open(open_targets)
        .run_on(|sender, display| Frame::new(sender, Some(display.clone())))
}

pub(crate) fn app_about() -> About {
    let translators = tr!("translator-credits");
    let translators = if translators == "translator-credits" {
        String::new()
    } else {
        translators
    };
    About::default()
        .name(tr!("app-title"))
        .icon(ID)
        .version(env!("CARGO_PKG_VERSION"))
        .website("https://github.com/hexmoss-dev/frame")
        .issues("https://github.com/hexmoss-dev/frame/issues")
        .license("GPL-3.0-or-later")
        .copyright("© sachesi")
        .comments(tr!("about-summary"))
        .translators(translators)
}

pub(crate) fn open_targets(targets: &[OpenTarget]) -> Vec<Message> {
    targets
        .iter()
        .find_map(|target| match target {
            OpenTarget::Path(path) => Some(if path.is_dir() {
                Message::OpenFolder(path.clone())
            } else {
                Message::Open(path.clone())
            }),
            OpenTarget::Uri(_) => None,
        })
        .into_iter()
        .collect()
}
