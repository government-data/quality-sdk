use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::*;
use crate::command::fake::Fake;
use crate::compose::DockerCompose;
use crate::host::Compose;
use crate::paths::Paths;

const COMPOSE: &str = "services:\n  coordinator: { image: c }\n  \
    lake-proxy: { image: p, network_mode: \"service:coordinator\" }\n  \
    runner: { image: r }\n";

fn host(names: &[&str], address: &str) -> Host {
    Host {
        names: names.iter().map(|n| (*n).to_string()).collect(),
        address: address.into(),
    }
}

#[test]
fn each_name_of_each_machine_goes_on_the_master_s_services_with_their_own_network() {
    let hosts = [
        host(&["lake-1", "admin.lake-1"], "10.0.0.11"),
        host(&["bad name"], "10.0.0.12"),
        host(&["worker-1"], "not an address"),
    ];
    let text = override_text(COMPOSE, &|s| s != "runner", &hosts).unwrap();
    assert_eq!(
        text,
        "services:\n  coordinator:\n    extra_hosts:\n      \
         - \"lake-1:10.0.0.11\"\n      - \"admin.lake-1:10.0.0.11\"\n"
    );
    let none = override_text(COMPOSE, &|_| true, &[]).unwrap();
    assert_eq!(
        none,
        "services:\n  coordinator:\n    extra_hosts: []\n  runner:\n    extra_hosts: []\n"
    );
    let shared_only = override_text(COMPOSE, &|s| s == "lake-proxy", &hosts).unwrap();
    assert_eq!(shared_only, "services: {}\n");
    assert!(override_text("services: [", &|_| true, &hosts).is_err());
}

fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("agent-hosts-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(root: &Path, module: &str, manifest: &str, compose: &str) {
    let current = root.join("opt/quality-data").join(module).join("current");
    std::fs::create_dir_all(&current).unwrap();
    std::fs::write(current.join("module.yaml"), manifest).unwrap();
    std::fs::write(current.join("compose.yml"), compose).unwrap();
}

/// A fake the test keeps a handle on.
struct Shared(Rc<Fake>);
impl crate::command::Runner for Shared {
    fn run(&self, cmd: &crate::command::Cmd) -> Result<String, String> {
        self.0.run(cmd)
    }
}

#[test]
fn a_changed_file_brings_the_running_master_services_up_again_and_compose_reads_it() {
    let r = root("sync");
    put(&r, "engine", "name: engine\nversion: 0.1.0\n", COMPOSE);
    put(
        &r,
        "lake",
        "name: lake\nversion: 0.4.0\ntopology:\n  roles:\n    \
         - { name: lake, services: [rustfs], strategy: all }\n",
        "services:\n  rustfs: { image: r }\n",
    );
    let fake = Rc::new(Fake::default().answer("--status running", Ok("coordinator\n")));
    let mut c = DockerCompose::new(&Paths::under(&r));
    c.runner = Box::new(Shared(fake.clone()));
    let module = |v: &str| updater::state::Module {
        version: v.into(),
        images: Default::default(),
    };
    let modules = updater::state::Modules::from([
        ("engine".to_string(), module("0.1.0")),
        ("lake".to_string(), module("0.4.0")),
    ]);
    Compose::put_version(&c, "1.3.0", &modules, &[]).unwrap();
    let hosts = [host(&["lake-1"], "10.0.0.11")];

    assert!(c.sync_hosts(&hosts).unwrap().is_empty());
    let file = r.join("opt/quality-data/engine/hosts.yml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("- \"lake-1:10.0.0.11\""), "{text}");
    assert!(
        !r.join("opt/quality-data/lake/hosts.yml").exists(),
        "none of it runs here"
    );
    let lines = fake.lines();
    let up = lines.iter().find(|l| l.contains(" up ")).unwrap();
    assert!(up.contains(&format!("--file {}", file.display())), "{up}");
    assert!(
        up.ends_with("up --detach --no-build --no-deps coordinator"),
        "{up}"
    );

    // A version without the service: the file is not read until written again.
    let current = r.join("opt/quality-data/engine/current/compose.yml");
    std::fs::write(&current, "services:\n  runner: { image: r }\n").unwrap();
    assert!(!fits(&r.join("opt/quality-data"), "engine"));
    let line = c.compose("engine", &["ps"]).unwrap().line();
    assert!(!line.contains("hosts.yml"), "{line}");
    std::fs::write(&current, COMPOSE).unwrap();
    assert!(fits(&r.join("opt/quality-data"), "engine"));

    // Unchanged: nothing written, nothing brought up.
    let before = fake.lines().len();
    assert!(c.sync_hosts(&hosts).unwrap().is_empty());
    assert_eq!(fake.lines().len(), before);
    std::fs::remove_dir_all(r).unwrap();
}
