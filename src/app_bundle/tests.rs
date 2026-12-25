use super::*;

#[test]
fn knows_programs_inside_a_bundle() {
    for (program, is_inside) in [
        ("/Applications/errand-api.app/Contents/MacOS/errand-api", true),
        ("/Applications/My Tools.app/Contents/MacOS/errand-api", true),
        ("/Applications/errand-api/Contents/MacOS/errand-api", false),
        ("/Applications/errand-api.app/errand-api", false),
        ("/usr/local/bin/errand-api", false),
        ("errand-api", false),
    ] {
        assert_eq!(contains(Path::new(program)), is_inside, "{program}");
    }
}
