use super::*;
const SOLVED: [u8; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 0];
fn moves(board: &[u8; 9]) -> Vec<usize> {
    let Some(gap) = board.iter().position(|&n| n == 0) else {
        return vec![];
    };
    (0usize..9)
        .filter(|&i| i.abs_diff(gap) == 3 || (i / 3 == gap / 3 && i.abs_diff(gap) == 1))
        .collect()
}
fn shuffle() -> [u8; 9] {
    let mut board = SOLVED;
    let mut gap = 8;
    let mut last = 9;
    let mut rng = rand::thread_rng();
    for _ in 0..8 {
        let mut options = moves(&board);
        options.retain(|&i| i != last);
        let next = *options.choose(&mut rng).unwrap();
        board.swap(gap, next);
        last = gap;
        gap = next;
    }
    board
}
impl WorldState {
    pub(super) fn show_puzzle(&mut self, name: &str) {
        let board = self
            .players
            .get_mut(name)
            .unwrap()
            .trails
            .puzzle
            .get_or_insert_with(shuffle);
        let rows: Vec<String> = board
            .chunks(3)
            .map(|row| {
                row.iter()
                    .map(|&n| {
                        if n == 0 {
                            '_'
                        } else {
                            char::from(b'0'.saturating_add(n))
                        }
                    })
                    .collect()
            })
            .collect();
        let mut options: Vec<String> = moves(board)
            .iter()
            .map(|&i| format!("Slide {}", board[i]))
            .collect();
        options.push("Put away".into());
        self.trail_menu(
            name,
            DialogueView {
                npc_index: 0,
                name: "Puzzle box - make 123 / 456 / 78_".into(),
                line: rows.join(" / "),
                options,
            },
            SLIDE,
        );
    }
    pub(super) fn slide(&mut self, name: &str, choice: u8) {
        let p = self.players.get_mut(name).unwrap();
        if !matches!(active(p), Some((PUZZLE, Task::Slide))) {
            return;
        }
        let Some(board) = p.trails.puzzle.as_mut() else {
            return;
        };
        let Some(&tile) = moves(board).get(usize::from(choice)) else {
            return;
        };
        let gap = board.iter().position(|&n| n == 0).unwrap();
        board.swap(gap, tile);
        if *board == SOLVED {
            self.advance(name, PUZZLE);
        } else {
            self.show_puzzle(name);
        }
    }
}
