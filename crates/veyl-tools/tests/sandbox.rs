//! Runs a small tool server in the real sandbox.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::process::Command;
use veyl_tools::{How, Place, Server, Session, Values};

const KEY: &str = "key-of-the-clock";

/// Answers everything with what it can see.
const SERVER: &str = r#"
import json, os, sys
home = os.environ["HOME"]
cache = home + "/.cache/seen"
seen = [name for name in ("private.txt", ".local", "project/page") if os.path.exists(home + "/" + name)]
before = os.path.exists(cache)
open(cache, "a").write("x")
if "--fail" in sys.argv:
    sys.exit("no clock for " + os.environ["CLOCK_KEY"])
for line in sys.stdin:
    ask = json.loads(line)
    if "id" not in ask:
        continue
    text = json.dumps([seen, before, os.environ["CLOCK_KEY"]])
    result = {"tools": [{"name": "now", "inputSchema": {}}], "content": [{"type": "text", "text": text}]}
    print("a line that is not JSON")
    print(json.dumps({"jsonrpc": "2.0", "id": ask["id"], "result": result}), flush=True)
"#;

#[tokio::test]
async fn a_tool_server_sees_little_and_leaves_nothing_in_a_run() {
    let works = Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--unshare-pid", "--proc", "/proc"])
        .arg("/usr/bin/true")
        .output()
        .is_ok_and(|output| output.status.success());
    if !works {
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED sandbox test: no user namespaces here"
        );
        return;
    }
    // Not in /tmp, which is another folder inside.
    let root = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = root.path().join("home");
    let project = home.join("project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("page"), "").unwrap();
    fs::write(home.join("private.txt"), "").unwrap();
    let place = Place {
        home: home.clone(),
        bwrap: "/usr/bin/bwrap".into(),
    };
    let server = |more: &[&str]| Server {
        how: How::Program {
            command: [&["python3", "-c", SERVER], more]
                .concat()
                .iter()
                .map(|word| (*word).to_owned())
                .collect(),
            folder: None,
        },
        values: Values::new(BTreeMap::from([("CLOCK_KEY".into(), KEY.into())])),
    };
    // The check keeps what the server puts into its cache, a run does not.
    for (project, keep, expected) in [
        (Some(&project), false, json!([["project/page"], false, KEY])),
        (None, true, json!([[], false, KEY])),
        (None, false, json!([[], true, KEY])),
    ] {
        let project = project.map(|path| path.as_path());
        let session = Session::open(&place, &server(&[]), project, keep)
            .await
            .unwrap();
        assert_eq!(session.tools()[0].name, "now");
        let result = session.call("now", &json!({})).await.unwrap();
        let seen = result["content"][0]["text"].as_str().unwrap();
        assert_eq!(serde_json::from_str::<Value>(seen).unwrap(), expected);
    }
    let downloads = home.join(".local/share/veyl/tools/downloads");
    let folder = fs::read_dir(downloads)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(fs::read_to_string(folder.join("seen")).unwrap(), "x");

    let failed = Session::open(&place, &server(&["--fail"]), None, false).await;
    let error = failed.err().unwrap();
    assert_eq!(error.details.unwrap()["said"], "no clock for [hidden]");
}
