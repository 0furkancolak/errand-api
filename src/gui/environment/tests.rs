use std::fs;

use super::*;

#[test]
fn switches_between_files_and_reads_them_again() {
    let dir = std::env::temp_dir().join(format!("errand-api-environments-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("staging.env"), "a=1").unwrap();
    fs::write(dir.join("default.env"), "a=1\nb=2").unwrap();
    let workspace = Workspace::open(Some(dir.clone())).unwrap();
    let mut environments = Environments::open(&workspace, Some(Path::new("staging")));
    assert_eq!(environments.current().unwrap().name, "staging");
    let names = ["a".to_owned(), "b".to_owned()];
    assert_eq!(environments.current().unwrap().count_missing(names.iter()), 1);

    environments.switch_to_next();
    assert_eq!(environments.current().unwrap().name, "default");
    fs::write(dir.join("default.env"), "broken").unwrap();
    environments.reload();
    assert!(environments.current().unwrap().variables.is_err());

    fs::write(dir.join("new.env"), "a=1").unwrap();
    environments.find_new(&workspace);
    assert_eq!(environments.all().len(), 3);
    fs::remove_dir_all(&dir).unwrap();
}
