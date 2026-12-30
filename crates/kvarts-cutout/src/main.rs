//! What the neural nets tell about a wallpaper (docs/WIDGETS.md): the subject, cut out so that desktop widgets can
//! stand behind it, and the depth of every point, for the parallax with volume.
//! Nothing of the neural net ships with Kvarts: the model and ONNX Runtime are downloaded when the user asks.
//!
//!   kvarts-cutout status                 what is installed, as JSON
//!   kvarts-cutout fetch <model>          download (lines of {"progress": 0..1})
//!   kvarts-cutout remove <model>
//!   kvarts-cutout cut <picture> <model>   -> {"file": cut-out PNG} or {"file": null} (no subject found)
//!   kvarts-cutout depth <picture> <model> -> {"file": grey PNG, white is near} or {"file": null} (the picture is flat)
//!   kvarts-cutout palette <picture>     -> {"dominant", "accent", "light", "dark"}: #rrggbb colours of the picture
//!
//! The models of `cut`: light, quality, precise. Of `depth`: depth-small, depth-base, depth-large.
//! Every failure is one line {"error": code} and exit status 1; the codes are told to the user by the editor.

mod cut;
mod depth;
mod fetch;

use std::path::PathBuf;
use std::process::ExitCode;

pub struct Model {
    pub id: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    mean: [f32; 3],
    std: [f32; 3],
    /// the net answers with logits
    sigmoid: bool,
    /// free memory it takes to run, bytes
    needs: u64,
}

pub const MODELS: [Model; 3] = [
    Model {
        id: "light",
        file: "isnet-general-use.onnx",
        url: "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx",
        sha256: "60920e99c45464f2ba57bee2ad08c919a52bbf852739e96947fbb4358c0d964a",
        bytes: 178_648_008,
        mean: [0.5, 0.5, 0.5],
        std: [1.0, 1.0, 1.0],
        sigmoid: false,
        needs: 2_500_000_000,
    },
    Model {
        id: "quality",
        file: "birefnet-general-lite.onnx",
        url: "https://github.com/danielgatis/rembg/releases/download/v0.0.0/BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx",
        sha256: "5600024376f572a557870a5eb0afb1e5961636bef4e1e22132025467d0f03333",
        bytes: 224_005_088,
        mean: [0.485, 0.456, 0.406],
        std: [0.229, 0.224, 0.225],
        sigmoid: true,
        needs: 8_000_000_000,
    },
    // BiRefNet-V2 trained on salient objects: the variant trained on DIS5K tears holes into smooth surfaces
    Model {
        id: "precise",
        file: "birefnet-v2-hrsod-fp16.onnx",
        url: "https://huggingface.co/ZhengPeng7/BiRefNet-V2-HRSOD/resolve/1fbdef2fb07a3b78c240a978cef356aeaef7e13d/onnx/model_fp16.onnx",
        sha256: "a7bdcc7f725375f4c31cc04e8f082d679e37410a34e566a428000037e171f9ab",
        bytes: 626_080_395,
        mean: [0.485, 0.456, 0.406],
        std: [0.229, 0.224, 0.225],
        sigmoid: true,
        needs: 6_500_000_000,
    },
];

/// Depth Anything V2 as exported by onnx-community, each at one revision. Small is Apache-2.0; Base and Large are
/// CC BY-NC 4.0, so for non-commercial use only, which the interface says next to them.
pub const DEPTH_MODELS: [Model; 3] = [
    depth_model(
        "depth-small",
        "depth-anything-v2-small.onnx",
        "https://huggingface.co/onnx-community/depth-anything-v2-small/resolve/4472b7362082ad9968fee890ca0f1e5aca36b93d/onnx/model.onnx",
        "afb6a5c28f3b6bf1618c6e43f02073ef9dfdc70e937502d51603e57b0a1df10c",
        99_060_839,
        1_500_000_000,
    ),
    depth_model(
        "depth-base",
        "depth-anything-v2-base.onnx",
        "https://huggingface.co/onnx-community/depth-anything-v2-base/resolve/dd4557d492cd7b563738ac8d9ccff9094620983c/onnx/model.onnx",
        "dab40f67d5ead5e0ed52acfae41a717a708b02bc57f6cb761c5de828f26a7289",
        388_917_010,
        2_500_000_000,
    ),
    depth_model(
        "depth-large",
        "depth-anything-v2-large.onnx",
        "https://huggingface.co/onnx-community/depth-anything-v2-large/resolve/1fa1591c7b080e98da9655827c3a33a3972a4a83/onnx/model.onnx",
        "a93aa89b5e92e30e0afbe0f7c3ec692b35cfca791ae9004a190fb0ca2010e905",
        1_336_922_232,
        5_000_000_000,
    ),
];

const fn depth_model(id: &'static str, file: &'static str, url: &'static str, sha256: &'static str, bytes: u64, needs: u64) -> Model {
    Model { id, file, url, sha256, bytes, needs, mean: [0.485, 0.456, 0.406], std: [0.229, 0.224, 0.225], sigmoid: false }
}

fn xdg(var: &str, under_home: &str) -> PathBuf {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(under_home))
}
pub fn models_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("kvarts/models")
}
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("kvarts/cutout")
}

/// A line of /proc/meminfo, in bytes.
pub fn meminfo(key: &str) -> u64 {
    std::fs::read_to_string("/proc/meminfo")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok())
        .map_or(0, |kb| kb * 1024)
}

fn status() -> serde_json::Value {
    let models: serde_json::Map<String, serde_json::Value> = MODELS
        .iter()
        .chain(&DEPTH_MODELS)
        .map(|m| {
            let v = serde_json::json!({ "installed": models_dir().join(m.file).is_file() && fetch::runtime().is_file(),
                                        "megabytes": (m.bytes + 500_000) / 1_000_000,
                                        "enough_memory": meminfo("MemTotal") > m.needs + 2_000_000_000 });
            (m.id.to_string(), v)
        })
        .collect();
    serde_json::json!({ "models": models })
}

fn run(args: &[String]) -> anyhow::Result<serde_json::Value> {
    let of = |list: &'static [Model], id: &String| list.iter().find(|m| m.id == id).ok_or_else(|| anyhow::anyhow!("usage"));
    let model = |id: &String| of(&MODELS, id).or_else(|_| of(&DEPTH_MODELS, id));
    match args {
        [cmd] if cmd == "status" => Ok(status()),
        [cmd, id] if cmd == "fetch" => fetch::fetch(model(id)?).map(|()| status()),
        [cmd, id] if cmd == "remove" => {
            let _ = std::fs::remove_file(models_dir().join(model(id)?.file));
            Ok(status())
        }
        [cmd, picture] if cmd == "palette" => kvarts_config::palette::palette(picture.as_ref()),
        [cmd, picture, id] if cmd == "cut" => cut::cut(picture.as_ref(), of(&MODELS, id)?).map(|file| serde_json::json!({ "file": file })),
        [cmd, picture, id] if cmd == "depth" => depth::depth(picture.as_ref(), of(&DEPTH_MODELS, id)?).map(|file| serde_json::json!({ "file": file })),
        _ => anyhow::bail!("usage"),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("{}", serde_json::json!({ "error": e.to_string() }));
            eprintln!("kvarts-cutout: {e:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// the environment is shared by the whole test process
    static ENV: Mutex<()> = Mutex::new(());

    fn with_env<T>(vars: &[(&str, Option<&str>)], f: impl FnOnce() -> T) -> T {
        let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let old: Vec<_> = vars.iter().map(|(k, _)| (*k, std::env::var_os(k))).collect();
        for (k, v) in vars {
            unsafe {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
        let r = f();
        for (k, v) in old {
            unsafe {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
        r
    }

    #[test]
    fn xdg_prefers_the_variable_then_home() {
        with_env(&[("KV_T", Some("/x/y")), ("HOME", Some("/home/u"))], || {
            assert_eq!(xdg("KV_T", ".a/b"), PathBuf::from("/x/y"));
        });
        with_env(&[("KV_T", None), ("HOME", Some("/home/u"))], || {
            assert_eq!(xdg("KV_T", ".a/b"), PathBuf::from("/home/u/.a/b"));
        });
        with_env(&[("KV_T", Some("")), ("HOME", Some("/home/u"))], || {
            assert_eq!(xdg("KV_T", ".a/b"), PathBuf::from("/home/u/.a/b"), "an empty variable counts as unset");
        });
    }

    #[test]
    fn dirs_live_under_kvarts() {
        with_env(&[("XDG_DATA_HOME", Some("/d")), ("XDG_CACHE_HOME", Some("/c"))], || {
            assert_eq!(models_dir(), PathBuf::from("/d/kvarts/models"));
            assert_eq!(cache_dir(), PathBuf::from("/c/kvarts/cutout"));
        });
        with_env(&[("XDG_DATA_HOME", None), ("XDG_CACHE_HOME", None), ("HOME", Some("/h"))], || {
            assert_eq!(models_dir(), PathBuf::from("/h/.local/share/kvarts/models"));
            assert_eq!(cache_dir(), PathBuf::from("/h/.cache/kvarts/cutout"));
        });
    }

    #[test]
    fn models_are_distinct_and_well_formed() {
        let ids: Vec<_> = MODELS.iter().map(|m| m.id).collect();
        assert_eq!(ids, ["light", "quality", "precise"]);
        let files: std::collections::HashSet<_> = MODELS.iter().flat_map(|m| [m.file, m.url, m.sha256]).collect();
        assert_eq!(files.len(), MODELS.len() * 3);
        for m in &MODELS {
            assert!(m.std.iter().all(|s| *s > 0.0));
            assert!(m.mean.iter().all(|s| (0.0..=1.0).contains(s)));
            assert!(m.needs >= 1_000_000_000);
        }
        assert!(MODELS[1].needs > MODELS[0].needs && MODELS[1].bytes > MODELS[0].bytes);
    }

    #[test]
    fn meminfo_reads_bytes_and_unknown_keys_are_zero() {
        assert!(meminfo("MemTotal") > 100 * 1024 * 1024);
        assert_eq!(meminfo("NoSuchKey"), 0);
        assert_eq!(meminfo("Mem"), 0, "only a whole key matches");
    }

    #[test]
    fn status_reports_every_model_as_not_installed_in_an_empty_folder() {
        let d = std::env::temp_dir().join(format!("kvarts-cutout-status-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let v = with_env(&[("XDG_DATA_HOME", d.to_str())], status);
        for m in &MODELS {
            let e = &v["models"][m.id];
            assert_eq!(e["installed"], false);
            assert_eq!(e["megabytes"], (m.bytes + 500_000) / 1_000_000);
            assert!(e["enough_memory"].is_boolean());
        }
    }

    #[test]
    fn a_model_counts_as_installed_only_with_its_runtime() {
        let d = std::env::temp_dir().join(format!("kvarts-cutout-inst-{}", std::process::id()));
        let models = d.join("kvarts/models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join(MODELS[0].file), b"w").unwrap();
        let v = with_env(&[("XDG_DATA_HOME", d.to_str())], status);
        assert_eq!(v["models"]["light"]["installed"], false);
        let lib = with_env(&[("XDG_DATA_HOME", d.to_str())], || fetch::runtime());
        std::fs::create_dir_all(lib.parent().unwrap()).unwrap();
        std::fs::write(&lib, b"so").unwrap();
        let v = with_env(&[("XDG_DATA_HOME", d.to_str())], status);
        assert_eq!(v["models"]["light"]["installed"], true);
        assert_eq!(v["models"]["quality"]["installed"], false);
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn bad_command_lines_are_a_usage_error() {
        for a in [&[][..], &["nope"], &["status", "x"], &["fetch"], &["fetch", "huge"], &["remove", "huge"], &["cut", "p"], &["cut", "p", "huge"], &["cut", "p", "light", "extra"]] {
            let e = run(&args(a)).unwrap_err();
            assert_eq!(e.to_string(), "usage", "{a:?}");
        }
    }

    #[test]
    fn remove_deletes_the_weights_and_reports() {
        let d = std::env::temp_dir().join(format!("kvarts-cutout-rm-{}", std::process::id()));
        let models = d.join("kvarts/models");
        std::fs::create_dir_all(&models).unwrap();
        let f = models.join(MODELS[1].file);
        std::fs::write(&f, b"w").unwrap();
        let v = with_env(&[("XDG_DATA_HOME", d.to_str())], || run(&args(&["remove", "quality"]))).unwrap();
        assert!(!f.exists());
        assert!(v["models"]["quality"].is_object());
        // removing what is not there is fine
        with_env(&[("XDG_DATA_HOME", d.to_str())], || run(&args(&["remove", "quality"]))).unwrap();
    }

    #[test]
    fn status_command_returns_the_models_object() {
        let v = run(&args(&["status"])).unwrap();
        assert_eq!(v["models"].as_object().unwrap().len(), MODELS.len() + DEPTH_MODELS.len());
    }

    #[test]
    fn depth_models_are_distinct_from_each_other_and_from_the_rest() {
        let all: Vec<&Model> = MODELS.iter().chain(&DEPTH_MODELS).collect();
        for (i, m) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|o| o.id != m.id && o.file != m.file && o.sha256 != m.sha256), "{}", m.id);
        }
        assert_eq!(DEPTH_MODELS.map(|m| m.id), ["depth-small", "depth-base", "depth-large"]);
    }

    #[test]
    fn each_command_takes_only_its_own_models() {
        for a in [["cut", "x.png", "depth-small"], ["depth", "x.png", "light"]] {
            assert_eq!(run(&args(&a)).unwrap_err().to_string(), "usage", "{a:?}");
        }
    }
}
