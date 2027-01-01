//! What the board keeps, drops and calls news.

use super::*;

fn create_board(num_lines_kept: usize) -> Board {
    let settings = ProcessSettings {
        stdout: StreamMode::Lines,
        stderr: StreamMode::Discard,
        num_lines_kept,
        ..ProcessSettings::default()
    };
    Board::new(&settings, 42)
}

fn write_lines(board: &Board, lines: &[&str]) {
    let lines = lines.iter().map(|line| (*line).to_owned()).collect();
    board.keep_lines(ProcessStream::Stdout, lines);
}

fn take_text(board: &Board) -> (Vec<String>, usize) {
    let (lines, num_dropped_lines) = board.take_lines();
    let text = lines.into_iter().map(|line| line.text).collect();
    (text, num_dropped_lines)
}

#[test]
fn the_oldest_lines_are_dropped_and_counted() {
    let board = create_board(2);
    write_lines(&board, &["1", "2", "3"]);
    write_lines(&board, &["4"]);

    assert_eq!(take_text(&board), (vec!["3".into(), "4".into()], 2));
    assert_eq!(take_text(&board), (vec![], 0));
}

#[test]
fn a_closed_board_keeps_the_lines_it_has_and_takes_no_more() {
    let board = create_board(10);
    write_lines(&board, &["before"]);

    board.close();
    write_lines(&board, &["after"]);

    assert_eq!(take_text(&board), (vec!["before".into()], 0));
}

#[test]
fn the_same_answer_again_is_no_news() {
    let board = create_board(10);
    let num_news = board.num_news();

    board.record_look(Look::Alive);
    assert_eq!(board.num_news(), num_news);

    board.record_look(Look::Unknown(io::Error::other("first")));
    board.record_look(Look::Unknown(io::Error::other("second")));
    assert_eq!(board.num_news(), num_news + 1);
    assert_eq!(board.take_no_answer().to_string(), "second");
}
