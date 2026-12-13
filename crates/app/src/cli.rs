//! Command line parsing. Every action in Able-ton is a command; this is the first surface.

use std::path::PathBuf;

use ableton_theme::ThemeKind;
use ableton_ui::{DetailPage, Screen};

pub const USAGE: &str = "\
Usage: ableton [options]

  --screenshot <path>    render one frame to a PNG and exit
  --size <WxH>           window size (default 1280x800)
  --theme <dark|light>   start with this theme (default dark)
  --screen <session|arrangement>  start view (default session)
  --detail <clip|device>  start detail page (default clip)
  --no-detail            hide the detail view
  --no-info              hide the info view
  --set <file.ablt>      open this Live Set at start
  --select <t>,<s>       select clip slot at track t, scene s (zero based)
  --launch               launch the selected clip slot at start
  --routing in|out       open the selected track's input or output list at start
  --focus <0-5>          focus a region at start, as Alt+0..Alt+5 does
  --a11y                 print the accessibility tree and exit
  --library <dir>        index a folder and list it in the Browser
  --library-query <text> filter the library list
  -h, --help             show this text
";

#[derive(Clone, Debug, PartialEq)]
pub struct Args {
    pub screenshot: Option<PathBuf>,
    pub width: f32,
    pub height: f32,
    pub theme: ThemeKind,
    pub screen: Screen,
    pub detail: DetailPage,
    pub no_detail: bool,
    pub no_info: bool,
    pub set: Option<PathBuf>,
    pub select: Option<(u16, u16)>,
    pub launch: bool,
    pub routing: Option<bool>,
    pub focus: Option<u8>,
    pub a11y: bool,
    pub library: Option<String>,
    pub library_query: String,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            screenshot: None,
            width: 1280.0,
            height: 800.0,
            theme: ThemeKind::Dark,
            screen: Screen::Session,
            detail: DetailPage::Clip,
            no_detail: false,
            no_info: false,
            set: None,
            select: None,
            launch: false,
            routing: None,
            focus: None,
            a11y: false,
            library: None,
            library_query: String::new(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum ParseError {
    Help,
    Unknown(String),
    MissingValue(String),
    BadValue { flag: String, value: String },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Help => write!(f, "help"),
            Self::Unknown(flag) => write!(f, "unknown option: {flag}"),
            Self::MissingValue(flag) => write!(f, "missing value for {flag}"),
            Self::BadValue { flag, value } => write!(f, "bad value for {flag}: {value}"),
        }
    }
}

impl Args {
    pub fn parse<I: Iterator<Item = String>>(mut it: I) -> Result<Self, ParseError> {
        let mut args = Args::default();
        while let Some(flag) = it.next() {
            match flag.as_str() {
                "-h" | "--help" => return Err(ParseError::Help),
                "--screenshot" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    args.screenshot = Some(PathBuf::from(value));
                }
                "--size" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    let (w, h) = parse_size(&value).ok_or_else(|| ParseError::BadValue {
                        flag,
                        value: value.clone(),
                    })?;
                    args.width = w;
                    args.height = h;
                }
                "--theme" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    args.theme = match value.as_str() {
                        "dark" => ThemeKind::Dark,
                        "light" => ThemeKind::Light,
                        _ => return Err(ParseError::BadValue { flag, value }),
                    };
                }
                "--screen" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    args.screen = match value.as_str() {
                        "session" => Screen::Session,
                        "arrangement" => Screen::Arrangement,
                        _ => return Err(ParseError::BadValue { flag, value }),
                    };
                }
                "--set" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    args.set = Some(PathBuf::from(value));
                }
                "--detail" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    args.detail = match value.as_str() {
                        "clip" => DetailPage::Clip,
                        "device" => DetailPage::Device,
                        _ => return Err(ParseError::BadValue { flag, value }),
                    };
                }
                "--select" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    let parsed = value
                        .split_once(',')
                        .and_then(|(t, s)| Some((t.parse::<u16>().ok()?, s.parse::<u16>().ok()?)));
                    match parsed {
                        Some((t, s)) => args.select = Some((t, s)),
                        None => return Err(ParseError::BadValue { flag, value }),
                    }
                }
                "--launch" => args.launch = true,
                "--routing" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    args.routing = Some(match value.as_str() {
                        "in" => false,
                        "out" => true,
                        _ => return Err(ParseError::BadValue { flag, value }),
                    });
                }
                "--focus" => {
                    let value = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                    match value.parse::<u8>() {
                        Ok(n) if n <= 5 => args.focus = Some(n),
                        _ => return Err(ParseError::BadValue { flag, value }),
                    }
                }
                "--a11y" => args.a11y = true,
                "--library" => {
                    args.library = Some(
                        it.next()
                            .ok_or_else(|| ParseError::MissingValue(flag.clone()))?,
                    );
                }
                "--library-query" => {
                    args.library_query = it
                        .next()
                        .ok_or_else(|| ParseError::MissingValue(flag.clone()))?;
                }
                "--no-detail" => args.no_detail = true,
                "--no-info" => args.no_info = true,
                other => return Err(ParseError::Unknown(other.to_string())),
            }
        }
        Ok(args)
    }
}

fn parse_size(s: &str) -> Option<(f32, f32)> {
    let (w, h) = s.split_once(['x', 'X'])?;
    let w: f32 = w.trim().parse().ok()?;
    let h: f32 = h.trim().parse().ok()?;
    if w < 320.0 || h < 240.0 {
        return None;
    }
    Some((w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Args, ParseError> {
        Args::parse(s.split_whitespace().map(str::to_string))
    }

    #[test]
    fn defaults() {
        let a = parse("").unwrap();
        assert_eq!(a.width, 1280.0);
        assert_eq!(a.height, 800.0);
        assert_eq!(a.theme, ThemeKind::Dark);
        assert_eq!(a.screen, Screen::Session);
        assert_eq!(a.screenshot, None);
    }

    #[test]
    fn screenshot_and_size() {
        let a = parse("--screenshot out/a.png --size 1920x1080").unwrap();
        assert_eq!(a.screenshot, Some(PathBuf::from("out/a.png")));
        assert_eq!((a.width, a.height), (1920.0, 1080.0));
    }

    #[test]
    fn selection_is_parsed() {
        assert_eq!(parse("--select 1,2").unwrap().select, Some((1, 2)));
        assert!(matches!(
            parse("--select 1").unwrap_err(),
            ParseError::BadValue { .. }
        ));
    }

    #[test]
    fn focus_region_is_parsed() {
        assert_eq!(parse("--focus 4").unwrap().focus, Some(4));
        assert!(parse("--focus 9").is_err());
    }

    #[test]
    fn routing_list_is_parsed() {
        assert_eq!(parse("--routing out").unwrap().routing, Some(true));
        assert_eq!(parse("--routing in").unwrap().routing, Some(false));
        assert_eq!(parse("").unwrap().routing, None);
        assert!(matches!(
            parse("--routing up").unwrap_err(),
            ParseError::BadValue { .. }
        ));
    }

    #[test]
    fn detail_page_is_parsed() {
        assert_eq!(parse("--detail device").unwrap().detail, DetailPage::Device);
        assert!(matches!(
            parse("--detail nope").unwrap_err(),
            ParseError::BadValue { .. }
        ));
    }

    #[test]
    fn set_path_is_parsed() {
        let a = parse("--set out/song.ablt").unwrap();
        assert_eq!(a.set, Some(PathBuf::from("out/song.ablt")));
    }

    #[test]
    fn theme_and_screen() {
        let a = parse("--theme light --screen arrangement").unwrap();
        assert_eq!(a.theme, ThemeKind::Light);
        assert_eq!(a.screen, Screen::Arrangement);
    }

    #[test]
    fn rejects_unknown_and_bad_values() {
        assert_eq!(
            parse("--bogus").unwrap_err(),
            ParseError::Unknown("--bogus".into())
        );
        assert!(matches!(
            parse("--size big").unwrap_err(),
            ParseError::BadValue { .. }
        ));
        assert_eq!(
            parse("--theme"),
            Err(ParseError::MissingValue("--theme".into()))
        );
    }
}
