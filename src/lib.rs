mod de;
pub mod error;

pub use de::*;
pub use error::*;

use serde::de::Deserialize;
use std::ffi::OsString;

fn deserialize<'a, T: Deserialize<'a>>(args: Vec<OsString>) -> (Result<T>, Deserializer) {
    let mut deserializer = Deserializer::new(args);
    let ret = T::deserialize(&mut deserializer);
    (ret, deserializer)
}

pub fn from_args<'a, T: Deserialize<'a>>(args: Vec<OsString>) -> (Result<T>, Vec<usize>) {
    let (t, d) = deserialize(args);
    let available_ixs = d
        .internal
        .iter()
        .enumerate()
        .filter_map(|(i, x)| x.1.then_some(i))
        .collect();
    (t, available_ixs)
}

// The "most convenient"
pub fn from_iter<'a, T: Deserialize<'a>, O: Into<OsString>>(
    args: impl IntoIterator<Item = O>,
) -> Result<T> {
    from_args(args.into_iter().map(|x| x.into()).collect()).0
}

pub fn from_env<'a, T: Deserialize<'a>>() -> (Result<T>, Vec<OsString>) {
    let mut args = std::env::args_os();
    let prog = args.next();
    let (t, d) = deserialize(args.collect());
    let omitted = prog
        .into_iter()
        .chain(d.internal.into_iter().filter_map(|x| x.1.then_some(x.0)))
        .collect();

    (t, omitted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(serde::Deserialize, Debug, PartialEq)]
    struct Nested {
        a: usize,
        b: Vec<usize>,
        c: HashMap<String, String>,
    }

    #[derive(serde::Deserialize, Debug, PartialEq)]
    struct MyStruct {
        a: usize,
        b: Nested,
        cd: Option<char>,
        de: bool,
    }

    fn to_os_vec(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn test_deserialization_variants() {
        // Case 1: Standard spaced arguments
        let args1 = to_os_vec(&[
            "-a",
            "1",
            "-b-a",
            "2",
            "-b-b",
            "10",
            "-b-b",
            "20",
            "-b-c-lang",
            "rust",
            "--cd",
            "z",
            "--de",
            "true",
        ]);
        let res1: MyStruct = from_iter(args1).unwrap();
        assert_eq!(res1.a, 1);
        assert_eq!(res1.b.b, vec![10, 20]);
        assert_eq!(res1.cd, Some('z'));

        // Case 2: Inlined '=' arguments
        let args2 = to_os_vec(&[
            "-a=5",
            "-b-a=50",
            "-b-b=100",
            "-b-c-mode=fast",
            "--de=false",
        ]);
        let res2: MyStruct = from_iter(args2).unwrap();
        assert_eq!(res2.a, 5);
        assert_eq!(res2.b.a, 50);
        assert_eq!(res2.cd, None); // Option is None because --c is missing
        assert_eq!(res2.de, false);

        // Case 3: Mixed formatting
        let args3 = to_os_vec(&[
            "-a",
            "42",
            "-b-a=24",
            "-b-b",
            "1",
            "-b-b=2",
            "-b-c-type=test",
            "--de",
            "true",
        ]);
        let res3: MyStruct = from_iter(args3).unwrap();
        assert_eq!(res3.a, 42);
        assert_eq!(res3.b.c.get("type").unwrap(), "test");
    }

    #[test]
    fn test_short_flags_bool_and_flatten() {
        use serde::Deserialize;

        #[derive(Deserialize, Debug, PartialEq)]
        struct Extra {
            level: usize,
            mode: String,
        }

        #[derive(Deserialize, Debug, PartialEq)]
        struct ShortStruct {
            // #[serde(alias = "a")] // alias is not supported
            alpha: usize,

            b: bool, // omit => false, present without value => true

            // difficult to make work: https://github.com/serde-rs/serde/issues/1881
            #[serde(flatten)]
            extra: Extra,
        }

        // Case 1: short flags, bool present without value
        let args1 = to_os_vec(&[
            "--alpha", "10", "-b", // should set beta = true
            "--level", "3", "--mode", "fast",
        ]);

        let res1: ShortStruct = from_iter(args1).map_err(|e| dbg!(e)).unwrap();
        assert_eq!(res1.alpha, 10);
        assert_eq!(res1.b, true);
        assert_eq!(res1.extra.level, 3);
        assert_eq!(res1.extra.mode, "fast");

        // Case 2: bool omitted => false
        let args2 = to_os_vec(&["--alpha=7", "--level=1", "--mode=slow"]);

        let res2: ShortStruct = from_iter(args2).unwrap();
        assert_eq!(res2.alpha, 7);
        assert_eq!(res2.b, false);
        assert_eq!(res2.extra.level, 1);
        assert_eq!(res2.extra.mode, "slow");
    }
}
