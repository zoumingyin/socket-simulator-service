//! 模板渲染、上下文构造、ID 与随机串生成。
//!
//! 约束：不引入 `regex` / `rand`，手写字符串扫描实现 `{{ ... }}` 替换；
//! ID 与随机串使用 `SystemTime + AtomicU64` 生成，进程内唯一。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// 进程内自增计数器，与系统时间混合生成唯一 id / 随机串。
static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 生成 `prefix_` + 12 位十六进制（对齐 Node `crypto.randomBytes(6).toString('hex')`）。
pub fn gen_id(prefix: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let counter = ID_COUNTER.fetch_add(1, Ordering::Relaxed) as u128;
    // 混合时间(128bit) 与计数器，取低 48 位 → 12 位 hex
    let mixed = (now ^ counter) & 0xFFFF_FFFF_FFFFu128;
    format!("{}_{:012x}", prefix, mixed)
}

const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// 生成可读的字母数字随机串（默认 16 位），用于模板 `{{random}}`。
pub fn random_token() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let counter = ID_COUNTER.fetch_add(1, Ordering::Relaxed).wrapping_mul(2654435761);
    let mut x = now ^ counter;
    let mut s = String::with_capacity(16);
    for _ in 0..16 {
        s.push(ALPHABET[(x % 62) as usize] as char);
        // 线性同余混洗，保证分布
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    }
    s
}

/// 当前 ISO 时间戳（毫秒级，对齐 Node `toISOString()`）。
pub fn now_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

/// 解析十六进制字符为数值。
fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// 简易百分号解码（对齐 Node `decodeURIComponent`），非法序列原样保留（lossy）。
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(a), Some(b)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((a << 4) | b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 判断表达式是否仅由 字母/数字/下划线/点/星号 组成（对齐 `[\w.*]`）。
fn is_valid_expr(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '*')
}

/// 按点号路径在 JSON 上下文中查找值（支持对象与数组下标）。
fn lookup(ctx: &Value, expr: &str) -> Option<Value> {
    let mut val = ctx;
    for key in expr.split('.') {
        match val {
            Value::Object(map) => val = map.get(key)?,
            Value::Array(arr) => {
                if let Ok(idx) = key.parse::<usize>() {
                    val = arr.get(idx)?;
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(val.clone())
}

/// 将查找到的值渲染为字符串：null→空串；对象/数组→JSON.stringify；其余→String()。
fn render_value(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Object(_) | Value::Array(_) => serde_json::to_string(v).unwrap_or_default(),
        other => other.to_string(),
    }
}

/// 手写模板渲染：替换 `{{ expr }}`，支持点号嵌套。
/// 未命中（路径不存在）保留原样；null/undefined→空串；对象→JSON.stringify。
pub fn render_template(tpl: &str, ctx: &Value) -> String {
    let chars: Vec<char> = tpl.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(tpl.len());
    let mut i = 0;
    while i < n {
        // 检测 `{{`
        if chars[i] == '{' && i + 1 < n && chars[i + 1] == '{' {
            // 查找最近的 `}}`
            let mut j = i + 2;
            let mut found = false;
            while j + 1 < n {
                if chars[j] == '}' && chars[j + 1] == '}' {
                    found = true;
                    break;
                }
                j += 1;
            }
            if found {
                let raw: String = chars[i..j + 2].iter().collect();
                let expr: String = chars[i + 2..j].iter().collect();
                let expr_trim = expr.trim();
                if is_valid_expr(expr_trim) {
                    match lookup(ctx, expr_trim) {
                        Some(v) => {
                            out.push_str(&render_value(&v));
                            i = j + 2;
                            continue;
                        }
                        None => {
                            // 未命中，保留原样
                            out.push_str(&raw);
                            i = j + 2;
                            continue;
                        }
                    }
                } else {
                    // 非法表达式，保留原样
                    out.push_str(&raw);
                    i = j + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 构造模板上下文（对齐 Node `handleMock` 的 ctx）。
/// `path` 为匹配到的路径参数，`query` 为查询参数，`body` 为请求体（已解析的 JSON）。
pub fn build_ctx(
    path: HashMap<String, String>,
    query: HashMap<String, String>,
    body: Value,
    method: &str,
) -> Value {
    let path_val = serde_json::to_value(&path).unwrap_or(Value::Object(Default::default()));
    let query_val = serde_json::to_value(&query).unwrap_or(Value::Object(Default::default()));
    serde_json::json!({
        "path": path_val,
        "query": query_val,
        "body": body,
        "method": method,
        "now": now_iso(),
        "random": random_token()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_simple() {
        let ctx = serde_json::json!({"path": {"id": "5"}});
        assert_eq!(render_template("id={{path.id}}", &ctx), "id=5");
    }

    #[test]
    fn test_render_missing_kept() {
        let ctx = serde_json::json!({"path": {}});
        assert_eq!(render_template("{{path.id}}", &ctx), "{{path.id}}");
    }

    #[test]
    fn test_render_object() {
        let ctx = serde_json::json!({"body": {"name": "x"}});
        assert_eq!(render_template("{{body}}", &ctx), "{\"name\":\"x\"}");
    }
}
