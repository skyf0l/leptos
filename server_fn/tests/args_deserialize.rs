//! The struct of arguments must read the same data as with `#[derive(Deserialize)]`, and return
//! the same errors.

#![cfg(feature = "browser")]

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use server_fn::ServerFnError;
use server_fn_macro_default::server;

#[server]
pub async fn no_args() -> Result<(), ServerFnError> {
    Ok(())
}

#[server]
pub async fn one_arg(id: u32) -> Result<(), ServerFnError> {
    Ok(())
}

#[server]
pub async fn four_args(
    r#type: String,
    note: Option<String>,
    #[server(default)] tags: Vec<String>,
    count: u8,
) -> Result<(), ServerFnError> {
    Ok(())
}

mod derived {
    use super::*;

    #[derive(Serialize, Deserialize)]
    pub struct NoArgs {}

    #[derive(Serialize, Deserialize)]
    pub struct OneArg {
        pub id: u32,
    }

    #[derive(Serialize, Deserialize)]
    pub struct FourArgs {
        pub r#type: String,
        pub note: Option<String>,
        #[serde(default)]
        pub tags: Vec<String>,
        pub count: u8,
    }
}

fn describe<T: Serialize, E: ToString>(
    result: Result<T, E>,
) -> Result<String, String> {
    result
        .map(|value| serde_json::to_string(&value).unwrap())
        .map_err(|err| err.to_string())
}

fn from_json<T: Serialize + DeserializeOwned>(
    input: &str,
) -> Result<String, String> {
    describe(serde_json::from_str::<T>(input))
}

fn from_query<T: Serialize + DeserializeOwned>(
    input: &str,
) -> Result<String, String> {
    let config = serde_qs::Config::new().use_form_encoding(true);
    describe(config.deserialize_str::<T>(input))
}

#[test]
fn no_args_are_read_like_the_derive() {
    for input in ["{}", "[]", "[1]", "null", r#"{"a":1}"#, "{"] {
        assert_eq!(
            from_json::<NoArgs>(input),
            from_json::<derived::NoArgs>(input),
            "{input}"
        );
    }
    for input in ["", "a=1"] {
        assert_eq!(
            from_query::<NoArgs>(input),
            from_query::<derived::NoArgs>(input),
            "{input}"
        );
    }
}

#[test]
fn one_arg_is_read_like_the_derive() {
    for input in [
        r#"{"id":1}"#,
        r#"{"id":1,"other":{"id":2}}"#,
        r#"{"id":1,"id":2}"#,
        r#"{"id":"a"}"#,
        r#"{"id":null}"#,
        "{}",
        "[1]",
        "[]",
        "[1,2]",
        "1",
    ] {
        assert_eq!(
            from_json::<OneArg>(input),
            from_json::<derived::OneArg>(input),
            "{input}"
        );
    }
    for input in ["id=1", "id=a", "", "id=1&id=2", "other=1"] {
        assert_eq!(
            from_query::<OneArg>(input),
            from_query::<derived::OneArg>(input),
            "{input}"
        );
    }
}

#[test]
fn optional_and_default_args_are_read_like_the_derive() {
    for input in [
        r#"{"type":"a","note":"b","tags":["c"],"count":1}"#,
        r#"{"count":1,"type":"a"}"#,
        r#"{"type":"a","note":null,"tags":null,"count":1}"#,
        r#"{"type":"a","count":256}"#,
        r#"{"note":"b","tags":[]}"#,
        r#"{"type":"a"}"#,
        r#"{"r#type":"a","count":1}"#,
        r#"{"type":"a","tags":["b"],"tags":["c"],"count":1}"#,
        r#"["a","b",["c"],1]"#,
        r#"["a",null]"#,
        r#"["a"]"#,
    ] {
        assert_eq!(
            from_json::<FourArgs>(input),
            from_json::<derived::FourArgs>(input),
            "{input}"
        );
    }
    for input in [
        "type=a&note=b&tags[0]=c&tags[1]=d&count=1",
        "type=a&count=1",
        "type=a&note=&count=1",
        "count=1",
        "type=a&count=x",
    ] {
        assert_eq!(
            from_query::<FourArgs>(input),
            from_query::<derived::FourArgs>(input),
            "{input}"
        );
    }
}
