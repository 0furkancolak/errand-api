use super::*;
use crate::gui::draft::Row;

fn request(order: Option<u32>) -> SavedRequest {
    SavedRequest { url: "{{base_url}}/x".to_owned(), order, ..Default::default() }
}

fn notebook(names: &[(&str, Option<u32>)]) -> Notebook {
    let parse = |&(name, order): &(&str, Option<u32>)| (RequestName::parse(name).unwrap(), request(order));
    Notebook::new(names.iter().map(parse).collect())
}

fn names(notebook: &Notebook) -> Vec<&str> {
    notebook.visible().iter().map(|id| notebook.cell(*id).unwrap().name.as_str()).collect()
}

fn find(notebook: &Notebook, name: &str) -> CellId {
    notebook.find(&RequestName::parse(name).unwrap()).unwrap()
}

#[test]
fn cells_stand_in_the_order_in_which_they_run() {
    let mut notebook =
        notebook(&[("b/x", None), ("b/a", None), ("b/z", Some(1)), ("top", None), ("b/c/n", None)]);
    assert_eq!(names(&notebook), ["top", "b/z", "b/a", "b/x", "b/c/n"]);
    assert_eq!(notebook.chapters(), ["b", "b/c"]);
    notebook.show_chapter(Some("b/c".to_owned()));
    assert_eq!(names(&notebook), ["b/c/n"]);
}

#[test]
fn a_new_cell_belongs_to_the_open_chapter() {
    let mut notebook = notebook(&[("a/x", None), ("b/y", None)]);
    notebook.show_chapter(Some("a".to_owned()));
    let id = notebook.add("a/new".to_owned(), Draft::default());
    assert_eq!(names(&notebook), ["a/x", "a/new"]);
    assert_eq!(notebook.unsaved(), 1);
    notebook.set_saved(id, RequestName::parse("a/b").unwrap(), request(None));
    assert_eq!(names(&notebook), ["a/b", "a/x"]);
    assert_eq!(notebook.unsaved(), 0);
    notebook.remove(id);
    notebook.remove(find(&notebook, "a/x"));
    assert_eq!(names(&notebook), ["b/y"]);
}

#[test]
fn moving_a_cell_numbers_its_folder_and_keeps_drafts() {
    let mut notebook = notebook(&[("a/x", None), ("a/y", None), ("a/z", None), ("b/w", None)]);
    let id = find(&notebook, "a/z");
    notebook.cell_mut(id).unwrap().draft.body = "draft".to_owned();
    for (id, request) in notebook.moved(id, Direction::Previous) {
        notebook.keep_order(id, request);
    }
    assert_eq!(names(&notebook), ["a/x", "a/z", "a/y", "b/w"]);
    assert!(notebook.cell(id).unwrap().draft.body == "draft" && notebook.unsaved() == 1);
    assert!(notebook.moved(find(&notebook, "a/y"), Direction::Next).is_empty());
    assert_eq!(notebook.moved(id, Direction::Next).len(), 2);
}

#[test]
fn values_are_awaited_only_from_the_cells_above() {
    let mut notebook = notebook(&[("a", None), ("b", None)]);
    let (first, second) = (find(&notebook, "a"), find(&notebook, "b"));
    let capture = Row { name: "id".to_owned(), value: "json $.id".to_owned() };
    notebook.cell_mut(first).unwrap().draft.captures.push(capture);
    assert_eq!(notebook.awaited_by(second), ["id"]);
    assert!(notebook.awaited_by(first).is_empty());
    assert_eq!(notebook.cell(first).unwrap().variables(), ["base_url"]);
}

#[test]
fn a_taken_name_gets_a_number() {
    let mut notebook = notebook(&[("a/x", None)]);
    assert_eq!(notebook.free_name("a/y").unwrap().as_str(), "a/y");
    notebook.add("a/x-2".to_owned(), Draft::default());
    assert_eq!(notebook.free_name("a/x").unwrap().as_str(), "a/x-3");
}

#[test]
fn a_run_goes_through_its_cells_once() {
    let notebook = notebook(&[("a", None), ("b", None)]);
    let mut run = Run::new(notebook.visible());
    assert_eq!([run.next(), run.next(), run.next()], [Some(CellId(1)), Some(CellId(2)), None]);
    run.count(true);
    assert_eq!((run.passed, run.failed), (0, 1));
}
