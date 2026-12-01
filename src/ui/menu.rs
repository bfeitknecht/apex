//! The hidden menu of the visuals.

use ratatui::Frame;

use super::theme::put_selected;
use crate::app::{App, Target};
use crate::visuals::VISUALS;

/// Start column, row and width of every entry in the hidden menu.
pub fn visual_ranges(width: usize, height: usize) -> Vec<(usize, usize, usize)> {
    let labels: Vec<&str> = VISUALS.iter().map(|visual| visual.label()).collect();
    let total: usize = labels.iter().map(|label| label.len()).sum::<usize>() + 2 * labels.len();
    if width >= total {
        let mut x = (width - total) / 2;
        labels
            .iter()
            .map(|label| {
                let range = (x, height / 2, label.len());
                x += label.len() + 2;
                range
            })
            .collect()
    } else {
        let top = height.saturating_sub(labels.len() + 1) / 2;
        labels
            .iter()
            .enumerate()
            .map(|(index, label)| {
                (
                    width.saturating_sub(label.len()) / 2,
                    top + index,
                    label.len(),
                )
            })
            .collect()
    }
}

/// The hidden menu: the visuals, centred, in `VISUALS` order.
pub(super) fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    for (index, &(x, y, _)) in visual_ranges(area.width as usize, area.height as usize)
        .iter()
        .enumerate()
    {
        put_selected(
            frame,
            x,
            y,
            VISUALS[index].label(),
            app.menu == index || app.hovered == Some(Target::MenuEntry(index)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_entries_are_centred_and_ordered() {
        let ranges = visual_ranges(80, 24);
        assert_eq!(ranges.len(), VISUALS.len());
        assert!(ranges.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(ranges.iter().all(|&(_, row, _)| row == 12));
    }

    #[test]
    fn narrow_terminals_stack_the_menu_entries() {
        let ranges = visual_ranges(10, 24);
        assert!(ranges.windows(2).all(|pair| pair[0].1 < pair[1].1));
    }
}
