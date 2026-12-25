use std::process::Command;

use super::*;

fn chosen(filters: &[&str], classes: &[&str]) -> ExceptionChoice {
    let owned = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    ExceptionChoice { filters: owned(filters), classes: owned(classes) }
}

#[test]
fn each_kind_chosen_is_an_option_for_the_classes() {
    let sent: Value = serde_json::from_str(&arguments(&chosen(&["uncaught", "raised"], &["KeyError"]))).unwrap();
    assert_eq!(sent["filters"], json!([]));
    let options = sent["exceptionOptions"].as_array().unwrap();
    let modes: Vec<&str> = options.iter().map(|option| option["breakMode"].as_str().unwrap()).collect();
    assert_eq!(modes, ["unhandled", "always"]);
    assert_eq!(options[0]["path"][0]["names"], json!(["Python Exceptions"]));
    assert_eq!(options[0]["path"][1]["names"].as_array().unwrap().len(), 1);

    let none: Value = serde_json::from_str(&arguments(&chosen(&[], &["KeyError"]))).unwrap();
    assert_eq!(none["exceptionOptions"], json!([]));
}

/// Has Python itself say which of the classes it knows are those chosen.
#[test]
fn a_class_is_told_by_its_name_or_that_of_one_it_extends() {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join("src/shop");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::write(package.join("orders.py"), "class Missing(LookupError):\n    class Inner(Exception): ...\nclass KeyError(Exception): ...\n").unwrap();
    let cases: &[(&[&str], &str)] = &[
        (&["KeyError"], "KeyError"),
        (&["LookupError"], "KeyError IndexError Missing Sub"),
        (&["shop.orders.Missing"], "Missing Sub"),
        (&["src.shop.orders.Missing"], "Missing Sub"),
        (&["orders.Missing"], "Missing Sub"),
        (&["other.Missing"], ""),
        (&["shop.orders.Missing.Inner", "IndexError"], "IndexError Missing.Inner"),
        (&["shop.orders.KeyError"], "orders.KeyError"),
        (&["tools.main.Own"], "Own"),
        (&["json.JSONDecodeError"], "JSONDecodeError"),
        (&["no.such.Thing"], ""),
    ];
    let checks: String = cases.iter().map(|(classes, _)| format!("print(told({}))\n", class_of(&chosen(&[], classes).classes))).collect();
    let main = format!(
        "import json\nfrom shop import orders\nclass Own(Exception): ...\nclass Sub(orders.Missing): ...\n\
         known = {{'KeyError': KeyError, 'IndexError': IndexError, 'Missing': orders.Missing, 'Missing.Inner': orders.Missing.Inner, \
         'orders.KeyError': orders.KeyError, 'Own': Own, 'Sub': Sub, 'JSONDecodeError': json.JSONDecodeError}}\n\
         def told(chosen): return ' '.join(name for name, thrown in known.items() if issubclass(thrown, chosen))\n{checks}"
    );
    let file = dir.path().join("src/main.py");
    std::fs::write(&file, main).unwrap();
    let Ok(output) = Command::new("python3").arg(&file).output() else { return };
    let printed = String::from_utf8_lossy(&output.stdout);
    let expected: Vec<&str> = cases.iter().map(|(_, expected)| *expected).collect();
    assert_eq!(printed.lines().collect::<Vec<_>>(), expected, "{}", String::from_utf8_lossy(&output.stderr));
}
