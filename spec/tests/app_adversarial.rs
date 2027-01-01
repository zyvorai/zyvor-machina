// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Hostile app files.

use machina_spec::AppSpec;

fn with(field: &str, value: &str) -> Result<AppSpec, String> {
    let mut m = vec![
        ("app", "web".to_string()),
        ("image", "nginx".to_string()),
        ("resources", "{ cpu: 1, memory: 1Gi }".to_string()),
    ];
    m.retain(|(k, _)| *k != field);
    m.push((field, value.to_string()));
    let text: String = m.iter().map(|(k, v)| format!("{k}: {v}\n")).collect();
    AppSpec::parse(&text)
}

#[test]
fn cpu_values_that_are_not_a_size_are_refused() {
    for cpu in [
        ".nan",
        ".inf",
        "-.inf",
        "'NaN'",
        "'inf'",
        "-1",
        "0",
        "0.049",
        "64.001",
        "1e300",
        "'0.5m'",
        "'-500m'",
        "'m'",
        "''",
        "null",
        "true",
        "[1]",
        "'64001m'",
        "99999999999999999999",
    ] {
        assert!(
            with("resources", &format!("{{ cpu: {cpu}, memory: 1Gi }}")).is_err(),
            "cpu {cpu}"
        );
    }
}

#[test]
fn memory_values_that_are_not_a_size_are_refused() {
    for memory in [
        "''",
        "Mi",
        "-1Gi",
        "0Mi",
        "15Mi",
        "1025Gi",
        "1.5Gi",
        "18446744073709551615Gi",
        "99999999999999999999Mi",
        "1GiMi",
        "' 1Gi'",
        "1G",
        "1gi",
    ] {
        assert!(
            with("resources", &format!("{{ cpu: 1, memory: {memory} }}")).is_err(),
            "memory {memory}"
        );
    }
}

#[test]
fn replica_counts_outside_the_range_are_refused() {
    for n in ["-1", "51", "1.5", "4294967297", "'3'x"] {
        assert!(with("replicas", n).is_err(), "replicas {n}");
    }
}

#[test]
fn names_that_could_break_a_container_name_are_refused() {
    for app in [
        "''",
        "-a",
        "a-",
        "A",
        "a_b",
        "a.b",
        "'a b'",
        "'a/b'",
        "é",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "\"a\\n\"",
    ] {
        assert!(with("app", app).is_err(), "app {app}");
    }
}

#[test]
fn images_that_could_be_read_as_a_flag_or_hold_control_characters_are_refused() {
    for image in ["''", "'-rm'", "'a b'", "\"a\\0b\"", "\"a\\nb\""] {
        assert!(with("image", image).is_err(), "image {image}");
    }
}

/// `/api/v1/apps/{project}/{name}`: HTTP clients resolve dot segments, so such an app cannot be read or deleted by name.
#[test]
fn projects_that_do_not_fit_in_a_url_are_refused() {
    for project in ["'.'", "'..'"] {
        assert!(
            with("project", project).is_err(),
            "project {project} accepted"
        );
    }
}

#[test]
fn a_blank_project_is_refused() {
    assert!(with("project", "'   '").is_err());
}

#[test]
fn what_is_stored_reads_back_the_same() {
    let s = AppSpec::parse("app: a\nimage: x\nresources: { cpu: 250m, memory: 2Gi }\ncommand: ['sh', '-c', 'a: b']\nenv: { A: 'yes', B: '1', C: '' }\nports: [1, 65535]\n").unwrap();
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(AppSpec::parse(&json).unwrap(), s);
}

#[test]
fn junk_never_panics() {
    let seed = "app: web\nimage: nginx\nreplicas: 3\nresources: { cpu: 500m, memory: 256Mi }\nenv: { A: b }\n";
    let bits = [
        "&a [*a]",
        "!!binary x",
        "{",
        "}",
        "[",
        "]",
        ":",
        "- ",
        "\n",
        " ",
        "'",
        "\"",
        "*x",
        "&x",
        "? ",
        "|",
        ">",
        "<<: ",
        "é",
        "\0",
        "999999999999999999999",
        ".nan",
        "Mi",
        "Gi",
        "m",
    ];
    let mut x: u64 = 7;
    let mut next = |n: usize| {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        (x >> 33) as usize % n
    };
    for _ in 0..20_000 {
        let mut s: Vec<char> = seed.chars().collect();
        for _ in 0..=next(4) {
            let at = next(s.len());
            let ins: Vec<char> = bits[next(bits.len())].chars().collect();
            let cut = next(3).min(s.len() - at);
            s.splice(at..at + cut, ins);
        }
        let _ = AppSpec::parse(&s.iter().collect::<String>());
    }
}

#[test]
fn alias_bombs_and_deep_nesting_end() {
    let mut bomb = String::from("a: &a [x,x,x,x,x,x,x,x,x]\n");
    for (prev, name) in [
        ("a", "b"),
        ("b", "c"),
        ("c", "d"),
        ("d", "e"),
        ("e", "f"),
        ("f", "g"),
        ("g", "h"),
        ("h", "i"),
    ] {
        bomb.push_str(&format!(
            "{name}: &{name} [{}]\n",
            vec![format!("*{prev}"); 9].join(",")
        ));
    }
    assert!(AppSpec::parse(&bomb).is_err());
    assert!(with("command", &("[".repeat(10_000) + &"]".repeat(10_000))).is_err());
}
