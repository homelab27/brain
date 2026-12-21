use std::{fmt::Write, sync::LazyLock};

use axum::{http::header, response::Html};
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, html};
use serde::Serialize;

const GUIDE: &str = include_str!("../../../../docs/GUIA.md");

#[derive(Serialize)]
pub struct CommandHelp {
    pub command: String,
    pub help: String,
}

static PAGE: LazyLock<String> = LazyLock::new(|| {
    let (index, guide) = render_guide(GUIDE);
    include_str!("../../web/help.html")
        .replace("{{guide-index}}", &index)
        .replace("{{guide}}", &guide)
        .replace("{{version}}", env!("CARGO_PKG_VERSION"))
});

pub(super) async fn page() -> Html<&'static str> {
    Html(PAGE.as_str())
}

pub(super) async fn css() -> ([(header::HeaderName, &'static str); 1], &'static str) {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_str!("../../web/help.css"),
    )
}

pub(super) async fn script() -> ([(header::HeaderName, &'static str); 1], &'static str) {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("../../web/help.js"),
    )
}

pub(super) async fn shell_script() -> ([(header::HeaderName, &'static str); 1], &'static str) {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("../../web/shell.js"),
    )
}

fn render_guide(source: &str) -> (String, String) {
    let options = Options::ENABLE_TABLES;
    let mut offsets: Vec<_> = Parser::new_ext(source, options)
        .into_offset_iter()
        .filter_map(|(event, range)| {
            matches!(
                event,
                Event::Start(Tag::Heading {
                    level: HeadingLevel::H2,
                    ..
                })
            )
            .then_some(range.start)
        })
        .collect();
    offsets.push(source.len());

    let mut index = String::new();
    let mut guide = String::new();
    for (number, limits) in offsets.windows(2).enumerate() {
        let chapter = &source[limits[0]..limits[1]];
        let title = chapter
            .lines()
            .next()
            .unwrap_or_default()
            .trim_start_matches('#')
            .trim();
        let label = title.split_once(". ").map_or(title, |(_, label)| label);
        let id = format!("guia-{}", number + 1);
        write!(index, "<li><a href=\"#{id}\">").unwrap();
        html::push_html(&mut index, std::iter::once(Event::Text(label.into())));
        index.push_str("</a></li>");

        write!(
            guide,
            "<section class=\"help-card guide-chapter\" id=\"{id}\">"
        )
        .unwrap();
        let events = Parser::new_ext(chapter, options).map(|event| match event {
            Event::Html(text) | Event::InlineHtml(text) => Event::Text(text),
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) if !dest_url.contains("://") && dest_url.ends_with(".md") => {
                Event::Start(Tag::Link {
                    link_type,
                    dest_url: format!(
                        "https://github.com/homelab27/brain/blob/main/docs/{dest_url}"
                    )
                    .into(),
                    title,
                    id,
                })
            }
            event => event,
        });
        html::push_html(&mut guide, events);
        guide.push_str("</section>");
    }
    (index, guide)
}
