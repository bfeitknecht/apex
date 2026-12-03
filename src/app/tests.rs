//! Navigation, input and animation tests for the shared application state.

use super::*;
use crate::{content, ui};

#[test]
fn scrolling_sections_and_footer() {
    for (width, height) in [(120, 40), (40, 40), (32, 20)] {
        let mut app = App::new();
        app.resize(width, height);
        let page = ui::portfolio_page(width as usize, height as usize);
        assert!(page.max_scroll() > 0);
        for (index, offset) in page.offsets.iter().enumerate() {
            app.select_section(index);
            assert_eq!(app.scroll_offset, *offset);
            assert_eq!(app.nav_index(), index);
        }
        app.key('G');
        assert_eq!(app.scroll_offset, page.max_scroll());
        app.key('g');
        app.key('g');
        assert_eq!(app.scroll_offset, 0);
        app.navigate(2);
        assert_eq!(app.scroll_offset, 2);
    }
}

#[test]
fn line_keys_and_hover_hit_testing() {
    let mut app = App::new();
    app.resize(80, 24);
    app.key('j');
    assert_eq!(app.scroll_offset, 1);
    app.key('k');
    assert_eq!(app.scroll_offset, 0);
    let nav_x = ui::nav_entries(80)[1].start;
    assert!(app.hover(nav_x, 1));
    assert_eq!(app.hovered, Some(Target::Nav(ui::NavItem::Section(1))));
    app.click(nav_x, 1);
    assert_eq!(app.nav_index(), 1);
    let page = ui::portfolio_page(80, 24);
    let link = &page.links[0];
    let (x, y) = (8 + link.start, 4 + link.row - app.scroll_offset);
    assert!(app.hover(x, y));
    assert_eq!(app.hovered, Some(Target::Link(0)));
    app.click(x, y);
    assert_eq!(app.focus, None);
    app.clear_hover();
    assert_eq!(app.hovered, None);
    assert!(!app.hover(2, 3));
    app.key('G');
    assert!(app.scroll_offset > 0);
    assert!(app.hover(2, 1));
    app.click(2, 1);
    assert_eq!(app.scroll_offset, 0);
}

#[test]
fn mouse_navigation_and_links() {
    let mut app = App::new();
    app.resize(80, 24);
    let x = ui::nav_entries(80)[2].start;
    app.click(x, 1);
    assert_eq!(app.nav_index(), 2);
    app.focus_link(false);
    assert_eq!(app.focus, Some(Focus::Logo));
}

#[test]
fn external_navigation_is_clickable_and_keyboard_focusable() {
    let mut app = App::new();
    app.resize(100, 24);
    for (index, link) in content::profile().links.iter().enumerate() {
        let x = ui::nav_entries(100)[index + 3].start;
        assert_eq!(app.click(x, 1), Some(link.url));
        assert_eq!(app.focus, None, "a click leaves no lit link behind");
    }
    app.select_section(0);
    app.focus_link(false); // logo
    for link in content::profile().links {
        app.focus_link(false);
        assert_eq!(app.activate(), Some(link.url));
    }
    app.focus_link(false);
    assert!(matches!(app.focus, Some(Focus::Link(_))));
}

#[test]
fn menu_opens_and_cycles_every_visual() {
    let mut app = App::new();
    app.resize(80, 24);
    for _ in 0..3 {
        app.click(2, 1);
    }
    assert_eq!(app.view, View::Visuals);
    let (x, y, _) = ui::visual_ranges(80, 24)[1];
    assert!(app.hover(x, y));
    app.click(x, y);
    assert_eq!(app.view, View::Lichen);
    app.back();
    assert_eq!(app.view, View::Visuals);
    app.menu = 0;
    app.activate();
    assert_eq!(app.view, View::Unicode);
    app.navigate(1);
    app.back();
    assert_eq!(app.view, View::Visuals);
    app.back();
    assert_eq!(app.view, View::Portfolio(0));
}

#[test]
fn crash_is_a_menu_entry_like_the_others() {
    let mut app = App::new();
    app.resize(80, 24);
    app.select_section(ui::section_count());
    assert_eq!(app.view, View::Visuals);
    let (x, y, _) = *ui::visual_ranges(80, 24).last().expect("menu entry");
    assert!(app.hover(x, y));
    app.click(x, y);
    assert_eq!(app.view, View::Crash);

    let blank = app.crash.cell(0, 0);
    assert!(app.tick(64), "the sweep advances");
    let painted = (0..80).any(|x| (0..25).any(|y| app.crash.cell(x, y) != blank));
    assert!(painted, "the sweep writes into video memory");

    app.key('-');
    assert_eq!(app.crash.pacer.period_ms(), 32);
    app.key('+');
    app.key('+');
    assert_eq!(app.crash.pacer.period_ms(), 8);
    for _ in 0..8 {
        app.key('+');
    }
    assert_eq!(app.crash.pacer.period_ms(), 1);
    for _ in 0..12 {
        app.key('-');
    }
    assert_eq!(app.crash.pacer.period_ms(), 256);
    assert!(app.tick(256), "the slowest speed still advances");
    app.key('0');
    assert_eq!(app.crash.pacer.period_ms(), 16);
    app.key(' ');
    assert!(!app.tick(100), "a paused sweep does not advance");
    app.key(' ');
    assert!(app.tick(16));

    app.key('+');
    app.key('r');
    assert_eq!(app.crash.cell(0, 0), blank, "reset starts over");
    assert_eq!(app.crash.pacer.period_ms(), 8, "reset keeps the speed");
    app.back();
    assert_eq!(app.view, View::Visuals);
}

#[test]
fn every_visual_is_reachable_from_the_menu() {
    for (index, visual) in crate::visuals::VISUALS.iter().enumerate() {
        let mut app = App::new();
        app.resize(80, 24);
        app.select_section(ui::section_count());
        app.menu = index;
        app.activate();
        assert!(app.view.is_visual(), "{visual:?} did not open");
        app.back();
        assert_eq!(app.view, View::Visuals);
    }
}

#[test]
fn logo_keyboard_gesture_and_fractal_controls() {
    let mut app = App::new();
    app.focus_link(false);
    assert_eq!(app.focus, Some(Focus::Logo));
    for _ in 0..3 {
        app.activate();
    }
    assert_eq!(app.view, View::Visuals);
    app.menu = 2;
    app.activate();
    assert_eq!(app.view, View::Fractal);
    let (x, y, scale) = (app.fractal.x(), app.fractal.y(), app.fractal.scale());
    app.key('l');
    app.key('j');
    app.key('+');
    assert!(app.fractal.x() > x && app.fractal.y() > y && app.fractal.scale() < scale);
    app.key('r');
    assert_eq!(
        (app.fractal.x(), app.fractal.y(), app.fractal.scale()),
        (x, y, scale)
    );
    assert!(app.tick(100));
    assert!(app.fractal.scale() < scale && app.fractal.phase() > 0.0);
    app.back();
    assert_eq!(app.view, View::Visuals);
    assert!(!app.tick(100));
}

#[test]
fn footer_documents_open_inside_the_terminal_and_return() {
    #[cfg(target_arch = "wasm32")]
    return;

    #[cfg(not(target_arch = "wasm32"))]
    for (width, height) in [(100, 24), (32, 16)] {
        let mut app = App::new();
        app.resize(width, height);
        app.key('G');
        let original_scroll = app.scroll_offset;
        let page = ui::portfolio_page(width as usize, height as usize);
        for document in [Document::Age, Document::Pgp, Document::Me] {
            let target = ui::LinkTarget::Document(document);
            let index = page
                .links
                .iter()
                .position(|link| link.target == target)
                .unwrap();
            let link = &page.links[index];
            let y = 4 + link.row - original_scroll;
            let x = page.row_x(link.row) + link.start;
            assert!(app.hover(x, y));
            assert_eq!(app.click(x, y), None);
            assert_eq!(app.view, View::Document(document));
            app.key('G');
            assert_eq!(
                app.document_scroll,
                ui::document_max_scroll(document, width as usize, height as usize)
            );
            app.back();
            assert_eq!(app.scroll_offset, original_scroll);
            assert!(matches!(app.view, View::Portfolio(_)));
            app.focus = Some(Focus::Link(index));
            assert_eq!(app.activate(), None);
            assert_eq!(app.view, View::Document(document));
            app.back();
        }
    }
}

#[test]
fn lichen_controls_work_inside_a_session() {
    let mut app = App::new();
    app.view = View::Visuals;
    app.menu = 1;
    app.activate();
    assert_eq!(app.view, View::Lichen);
    for _ in 0..20 {
        app.navigate(1);
    }
    let (width, height) = app.lichen.size();
    assert_eq!(
        app.lichen.pixelation(),
        width.max(height).next_power_of_two().trailing_zeros() as u8
    );
    app.key('-');
    assert_eq!(app.lichen.pacer.period_ms(), 132);
    app.key('+');
    assert_eq!(app.lichen.pacer.period_ms(), 66);
    app.key('+');
    assert!(app.lichen.pacer.period_ms() < 66);
    app.key('+');
    app.key('+');
    app.key('+');
    assert_eq!(app.lichen.pacer.period_ms(), 4);
    assert!(app.tick(16), "four generations at a 4 ms interval");
    app.key(' ');
    assert!(!app.tick(100), "paused colonies do not advance");
    app.key(' ');
    assert!(app.tick(1000), "catch-up is capped, not skipped");
    app.key('0');
    assert_eq!(app.lichen.pacer.period_ms(), 66);
    app.back();
    assert_eq!(app.view, View::Visuals);
}

#[test]
fn unicode_navigates_only_once_opened() {
    let mut app = App::new();
    app.resize(80, 24);
    app.view = View::Unicode;
    app.navigate(3);
    assert!(app.unicode.is_none(), "the catalogue is built on demand");
    app.view = View::Visuals;
    app.menu = 0;
    app.activate();
    assert_eq!(app.view, View::Unicode);
    assert!(app.unicode.is_some());
    app.key('r');
    app.navigate(-2);
}

#[test]
fn a_resize_with_a_focused_link_keeps_tab_working() {
    let mut app = App::new();
    app.resize(20, 24);
    app.focus_link(true);
    app.resize(120, 24);
    app.focus_link(true);
    app.focus_link(false);
    assert!(app.focus.is_some());
}

/// The bytes that a crossterm terminal (native, or SSH) receives for one frame.
fn terminal_bytes(app: &App, width: u16, height: u16) -> String {
    use ratatui::backend::CrosstermBackend;
    use ratatui::layout::Rect;
    use ratatui::{Terminal, TerminalOptions, Viewport};

    let mut output = Vec::<u8>::new();
    {
        let mut terminal = Terminal::with_options(
            CrosstermBackend::new(&mut output),
            TerminalOptions {
                viewport: Viewport::Fixed(Rect::new(0, 0, width, height)),
            },
        )
        .unwrap();
        terminal.draw(|frame| ui::draw(frame, app)).unwrap();
    }
    String::from_utf8(output).unwrap()
}

fn osc8(url: &str, text: &str) -> String {
    format!("\x1b]8;;{url}\x1b\\{text}\x1b]8;;\x1b\\")
}

#[test]
fn terminal_links_are_osc8_hyperlinks() {
    let (width, height) = (120, 40);
    let mut app = App::new();
    app.resize(width, height);

    // The top bar: the destinations after the three sections.
    let top = terminal_bytes(&app, width, height);
    for link in content::profile().links {
        let url = content::absolute(link.url);
        assert!(
            top.contains(&osc8(
                &url,
                &if link.is_subdomain() {
                    format!("({})", link.label)
                } else {
                    link.label.to_string()
                }
            )),
            "{url}"
        );
    }

    // The contact rows. The ` \` marker stays outside the link.
    app.select_section(2);
    let contact = terminal_bytes(&app, width, height);
    for row in content::profile()
        .contacts
        .iter()
        .filter(|c| !c.url.is_empty())
    {
        assert!(contact.contains(&osc8(row.url, row.label)), "{}", row.label);
    }

    // The footer: root-relative paths become absolute.
    app.key('G');
    let footer = terminal_bytes(&app, width, height);
    assert!(footer.contains(&osc8("https://0xbf.ch/age.txt", "age.txt")));
    assert!(footer.contains(&osc8("https://0xbf.ch/pgp.txt", "pgp.txt")));
    // The static version: `?static` keeps it in a browser.
    assert!(footer.contains(&osc8("https://0xbf.ch/?static", "</>")));
    // `me.` has no URL, so it gets no link.
    assert!(!footer.contains("\x1b\\me"));
}

#[test]
fn footer_ring_links_cover_their_labels_at_every_width() {
    for width in [40usize, 52, 64, 80, 120] {
        let page = ui::portfolio_page(width, 30);
        let label = |link: &ui::PageLink| -> String {
            page.rows[link.row]
                .text
                .chars()
                .skip(link.start)
                .take(link.end - link.start)
                .collect()
        };
        let footer: Vec<_> = page
            .links
            .iter()
            .filter(|link| link.row > page.footer_start)
            .map(label)
            .collect();
        let narrow = footer[5] == "<3";
        assert!(narrow || width > 40, "width {width}");
        let expected = if narrow {
            ["<", "o", ">", "<3", "</>", "?!"]
        } else {
            ["<<", "o", ">>", "me", "</>", "?!"]
        };
        assert_eq!(&footer[2..], expected, "width {width}");
        assert!(footer[0].starts_with("age") && footer[1].starts_with("pgp"));
        // One line at every width.
        assert!(
            page.rows[page.footer_start + 2].text.is_empty(),
            "width {width}"
        );
        let first = &page.rows[page.footer_start + 1].text;
        for (column, ch) in first.chars().enumerate() {
            if ch == '|' {
                assert!(
                    page.footer_marks.contains(&(column + ui::FOOTER_X - 1)),
                    "width {width}"
                );
            }
        }
    }
}

/// A cell's text without OSC 8 sequences.
fn visible(symbol: &str) -> String {
    let mut text = symbol.to_string();
    while let Some(start) = text.find("\x1b]8;;") {
        let Some(end) = text[start..].find("\x1b\\") else {
            break;
        };
        text.replace_range(start..start + end + 2, "");
    }
    text
}

#[test]
fn italic_marks_names_and_linked_words() {
    use ratatui::{backend::TestBackend, style::Modifier, Terminal};

    let (width, height) = (120u16, 40u16);
    let page = ui::portfolio_page(width as usize, height as usize);
    let italic_text = |section: usize| -> Vec<String> {
        let mut app = App::new();
        app.resize(width, height);
        app.select_section(section);
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| ui::draw(frame, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| {
                (0..width)
                    .filter(|&x| buffer[(x, y)].modifier.contains(Modifier::ITALIC))
                    .map(|x| visible(buffer[(x, y)].symbol()))
                    .collect::<String>()
            })
            .filter(|text| !text.is_empty())
            .collect()
    };
    let projects = italic_text(1);
    let names: Vec<&str> = content::profile().projects.iter().map(|p| p.name).collect();
    assert_eq!(projects[..names.len()], names[..], "only the names");
    let contacts: Vec<&str> = content::profile()
        .contacts
        .iter()
        .filter(|c| !c.url.is_empty())
        .map(|c| c.label)
        .collect();
    assert!(italic_text(2).starts_with(&contacts.iter().map(|c| c.to_string()).collect::<Vec<_>>()));
    let last = page.offsets.len() - 1;
    for (index, section) in content::profile().sections.iter().enumerate() {
        let words = italic_text(ui::FIXED_SECTIONS + index);
        let word = section.links[0].word.to_string();
        assert!(words.contains(&word) || index < last, "{}", section.title);
    }
}
