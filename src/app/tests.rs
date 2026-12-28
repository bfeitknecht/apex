use super::*;
use crate::{content, ui};

#[test]
fn scrolling_sections_and_footer() {
    for (width, height) in [(120, 40), (40, 40), (32, 20)] {
        let mut app = App::new();
        app.resize(width, height);
        let page = ui::portfolio_page(width as usize, height as usize, width < 60);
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
fn page_keys_and_letters_move_half_the_body() {
    let mut app = App::new();
    app.resize(80, 24);
    app.apply(Command::PageDown);
    assert_eq!(app.scroll_offset, 10);
    app.apply(Command::Key('u'));
    assert_eq!(app.scroll_offset, 0);
    app.apply(Command::Key('d'));
    assert_eq!(app.scroll_offset, 10);
    app.apply(Command::PageUp);
    assert_eq!(app.scroll_offset, 0);
}

#[test]
fn line_keys_and_hover_hit_testing() {
    let mut app = App::new();
    app.resize(80, 24);
    app.key('j');
    assert_eq!(app.scroll_offset, 1);
    app.key('k');
    assert_eq!(app.scroll_offset, 0);
    let nav_x = ui::nav_entries()[1].start;
    assert!(app.hover(nav_x, 1));
    assert_eq!(app.hovered, Some(Target::Nav(ui::NavItem::Section(1))));
    app.click(nav_x, 1);
    assert_eq!(app.nav_index(), 1);
    let page = ui::portfolio_page(80, 24, false);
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
    assert!(!app.hover(2, 1)); // the logo: the cell cursor inverts it
    app.click(2, 1);
    assert_eq!(app.scroll_offset, 0);
}

#[test]
fn the_rail_navigates_next_to_the_page() {
    let mut app = App::new();
    app.resize(40, 40);
    let column = |app: &App, x: u16| -> String {
        let height = app.page().rail_height(app.scroll_offset);
        let area = ratatui::layout::Rect::new(0, 0, 6, height as u16);
        let mut buffer = ratatui::buffer::Buffer::empty(area);
        ui::draw_rail(&mut buffer, app, 0..height);
        assert_eq!(buffer[(5, 0)].symbol(), "|");
        (0..14)
            .step_by(2)
            .map(|y| buffer[(x, y)].symbol().trim())
            .collect()
    };
    assert_eq!(column(&app, 3), "apcwbgs");
    for (section, y) in [(0, 3), (1, 5), (2, 7), (3, 9), (4, 11), (5, 13), (6, 15)] {
        assert_eq!(app.click(3, y), None);
        assert_eq!(app.nav_index(), section);
        assert_eq!(app.scroll_offset, app.page().offsets[section]);
        assert_eq!(column(&app, 2), "*");
        // The whole width of the rail and the divider below a letter are its target.
        assert!(app.hover(0, y + 1));
    }
    app.click(3, 1);
    assert_eq!(app.scroll_offset, 0);
    assert!(!app.hover(3, 17), "nothing below the last letter");
    assert!(!app.hover(20, 1), "the header holds no links");
    let page = app.page();
    assert_eq!(page.heading_at(0), "= 0xbf.ch");
    for (offset, label) in page.offsets[1..]
        .iter()
        .zip(["projects", "contact", "work"])
    {
        let label = format!("<{label}>");
        assert!(page.heading_at(*offset).ends_with(&label));
        assert!(!page.heading_at(offset - 1).ends_with(&label));
        assert!(
            page.rows[offset - 2].text.ends_with(&label),
            "it was in view"
        );
    }
    let link = page.links[0];
    let (x, y) = (page.row_x(link.row) + link.start, ui::BODY_Y + link.row);
    let full = page.rail_height(0);
    assert_eq!(full, 40 + 1 - ui::HEADER_ROWS);
    assert_eq!(
        page.rail_height(page.max_scroll()),
        40 - 2 - ui::HEADER_ROWS
    );
    assert!(app.hover(x, y));
    // The page scrolls through the row below the divider.
    app.navigate((link.row + 1) as i32);
    assert!(app.hover(x, ui::HEADER_ROWS));
    assert!(!app.hover(x, ui::HEADER_ROWS - 1));
}

#[test]
fn the_rail_replaces_a_bar_that_does_not_fit() {
    let mut app = App::new();
    app.resize(80, 24);
    assert!(!app.page().rail);
    app.set_touch(true);
    assert!(app.page().rail, "a touch screen always has the rail");
    app.set_touch(false);
    assert!(!app.page().rail);
    app.resize(40, 24);
    assert!(app.page().rail);
    let line = |app: &App, y: u16| -> String {
        let mut buffer = ratatui::buffer::Buffer::empty(ratatui::layout::Rect::new(0, 0, 40, 24));
        ui::draw(&mut buffer, app);
        (0..40).map(|x| visible(buffer[(x, y)].symbol())).collect()
    };
    app.click(3, 9);
    assert!(line(&app, 1).starts_with("  ^@ |  == hire me <work>"));
    assert!(line(&app, 2).starts_with(" ----+-----"));
    assert!(line(&app, 9).starts_with("  *w |  "));
    // The page scrolls through the row below the divider.
    let first = line(&app, 4);
    app.navigate(1);
    assert_eq!(line(&app, 3)[6..], first[6..]);
    // The footer is below the rail.
    app.key('G');
    assert!(line(&app, 22).starts_with(" ----+"));
    assert!(line(&app, 23).contains("age"));
    // No size breaks the drawing.
    for (width, height) in [(1, 1), (5, 3), (20, 8), (59, 5), (60, 4)] {
        app.resize(width, height);
        for key in ['g', 'g', 'j', 'G'] {
            app.key(key);
            let area = ratatui::layout::Rect::new(0, 0, width, height);
            ui::draw(&mut ratatui::buffer::Buffer::empty(area), &app);
        }
    }
}

#[test]
fn mouse_navigation_and_links() {
    let mut app = App::new();
    app.resize(80, 24);
    let x = ui::nav_entries()[2].start;
    app.click(x, 1);
    assert_eq!(app.nav_index(), 2);
    app.focus_link(false);
    assert_eq!(app.focus, Some(Focus::Logo));
}

#[test]
fn external_navigation_is_clickable_and_keyboard_focusable() {
    let mut app = App::new();
    app.resize(100, 24);
    for (index, link) in content::PROFILE.links.iter().enumerate() {
        let x = ui::nav_entries()[index + 3].start;
        let url = link.is_subdomain().then_some(link.url);
        app.select_section(0);
        assert_eq!(app.click(x, 1), url);
        assert_eq!(app.nav_index(), if url.is_some() { 0 } else { index + 3 });
        assert_eq!(app.focus, None, "a click leaves no lit link behind");
    }
    app.select_section(0);
    app.focus_link(false); // logo
    for link in content::PROFILE.links {
        app.focus_link(false);
        let url = link.is_subdomain().then_some(link.url);
        assert_eq!(app.activate(), url);
    }
    app.focus_link(false);
    assert!(matches!(app.focus, Some(Focus::Link(_))));
}

#[test]
fn enter_three_times_on_the_logo_opens_the_colony() {
    let mut app = App::new();
    app.resize(80, 24);
    app.key('G');
    app.focus_link(false);
    assert_eq!(app.focus, Some(Focus::Logo));
    app.activate();
    assert_eq!(app.scroll_offset, 0, "the first press goes to the top");
    app.activate();
    assert_eq!(app.view, View::Portfolio(0));
    app.activate();
    assert_eq!(app.view, View::Lichen);
    assert!(app.tick(100));
    app.back();
    assert_eq!(app.view, View::Portfolio(0));
    assert!(!app.tick(100), "a hidden colony does not advance");
}

#[test]
fn another_key_between_the_presses_starts_over() {
    let mut app = App::new();
    app.resize(80, 24);
    app.focus_link(false);
    app.activate();
    app.activate();
    app.apply(Command::LineDown);
    app.focus_link(false);
    app.activate();
    assert!(matches!(app.view, View::Portfolio(_)));
}

#[test]
fn clicks_on_the_logo_only_go_to_the_top() {
    let mut app = App::new();
    app.resize(80, 24);
    for _ in 0..5 {
        app.key('G');
        app.click(2, 1);
        assert_eq!(app.scroll_offset, 0);
    }
    assert_eq!(app.view, View::Portfolio(0));
    app.view = View::Lichen;
    app.click(10, 10);
    assert_eq!(app.view, View::Portfolio(0), "a click leaves the colony");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn footer_documents_open_inside_the_terminal_and_return() {
    for (width, height) in [(100, 24), (32, 16)] {
        let mut app = App::new();
        app.resize(width, height);
        app.key('G');
        let original_scroll = app.scroll_offset;
        let page = ui::portfolio_page(width as usize, height as usize, width < 60);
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
    app.view = View::Lichen;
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
    assert_eq!(app.view, View::Portfolio(0));
}

#[test]
fn a_resize_with_a_focused_link_keeps_tab_working() {
    let mut app = App::new();
    app.resize(20, 24);
    app.focus_link(true);
    app.resize(120, 24);
    assert_eq!(app.scroll_offset, app.page.max_scroll());
    assert_eq!(app.focus, Some(Focus::Link(app.page.links.len() - 1)));
    app.focus_link(true);
    assert_eq!(app.activate(), Some(content::STATIC_URL));
    app.focus_link(false);
    app.activate();
    assert!(app.help);
    app.apply(Command::SectionNext);
    assert!(app.help);
    app.back();
    app.resize(24, 20);
    assert_eq!(app.scroll_offset, app.page.max_scroll());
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
        terminal
            .draw(|frame| ui::draw(frame.buffer_mut(), app))
            .unwrap();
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
    for link in content::PROFILE.links {
        let label = osc8(link.url, &format!("[{}]", link.nav));
        assert_eq!(top.contains(&label), link.is_subdomain(), "{}", link.url);
    }
    assert!(!top.contains("0xbf.ch/cv"), "work goes to its section");

    // The contact rows. The ` \` marker stays outside the link.
    app.select_section(2);
    let contact = terminal_bytes(&app, width, height);
    for row in content::PROFILE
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
        let page = ui::portfolio_page(width, 30, false);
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
    let italic_text = |section: usize| -> Vec<String> {
        let mut app = App::new();
        app.resize(width, height);
        app.select_section(section);
        // The backend applies ForcedWidth to OSC 8 runs.
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| ui::draw(frame.buffer_mut(), &app))
            .unwrap();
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
    let names: Vec<&str> = content::PROFILE.projects.iter().map(|p| p.name).collect();
    assert_eq!(projects[..names.len()], names[..], "only the names");
    let contacts: Vec<&str> = content::PROFILE
        .contacts
        .iter()
        .filter(|c| !c.url.is_empty())
        .map(|c| c.label)
        .collect();
    assert!(italic_text(2).starts_with(&contacts.iter().map(|c| c.to_string()).collect::<Vec<_>>()));
    for (index, section) in content::PROFILE.sections.iter().enumerate() {
        let words = italic_text(ui::FIXED_SECTIONS + index);
        let word = section.links[0].word.to_string();
        assert!(words.contains(&word), "{}", section.title);
    }
}
