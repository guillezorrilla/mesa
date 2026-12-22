//! lib/secret-store.ts's `keychainStore`: the login Keychain's generic passwords through osascript,
//! the binary every Mesa item trusts. A value is read, written or deleted as core does it, and an
//! osascript that fails, does not start or runs past its 60 s is core's internal error.

use std::process::ExitCode;

const OSASCRIPT: &str = "/usr/bin/osascript";

/// The same script core runs, word for word.
const KEYCHAIN: &str = r#"ObjC.import('Foundation');
ObjC.import('Security');
function run(argv) {
  const key = (name) => ObjC.castRefToObject($[name]);
  const item = $.NSMutableDictionary.alloc.init;
  item.setObjectForKey(key('kSecClassGenericPassword'), key('kSecClass'));
  item.setObjectForKey($(argv[1]), key('kSecAttrService'));
  item.setObjectForKey($(argv[2]), key('kSecAttrAccount'));
  if (argv[0] === 'delete') return $.SecItemDelete(item);
  if (argv[0] === 'get') {
    item.setObjectForKey($.NSNumber.numberWithBool(true), key('kSecReturnData'));
    const found = Ref();
    const status = $.SecItemCopyMatching(item, found);
    if (status !== 0) return status;
    const data = ObjC.castRefToObject(found[0]);
    return '0 ' + $.NSString.alloc.initWithDataEncoding(data, $.NSUTF8StringEncoding).js;
  }
  $.SecItemDelete(item);
  item.setObjectForKey($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, key('kSecValueData'));
  return $.SecItemAdd(item, null);
}"#;

/// One call: the value after a found item's `0` (`Ok(None)` for errSecItemNotFound, but on
/// `set`), or core's internal error message.
fn call(
    op: &str,
    service: &str,
    account: &str,
    input: Option<&str>,
) -> Option<Result<Option<String>, String>> {
    let args = ["-l", "JavaScript", "-e", KEYCHAIN, op, service, account];
    let ran = crate::shared::process::exec(OSASCRIPT, &args, 60, input)?;
    let doing = match op {
        "get" => "read",
        "set" => "write",
        _ => op,
    };
    let stdout = match ran {
        Err(detail) => return Some(Err(format!("cannot {doing} the Keychain item: {detail}"))),
        Ok(stdout) => stdout,
    };
    let out = stdout.strip_suffix('\n').unwrap_or(&stdout);
    let status = out.split(' ').next().unwrap_or_default();
    Some(match status {
        "0" => Ok(Some(out.get(2..).unwrap_or_default().to_owned())),
        "-25300" if op != "set" => Ok(None),
        _ => Err(format!(
            "cannot {doing} the Keychain item: OSStatus {status}"
        )),
    })
}

/// `get`: the item's value, `None` when there is none.
pub fn get(service: &str, account: &str) -> Option<Result<Option<String>, String>> {
    call("get", service, account, None)
}

/// `set`: values are printable ASCII.
pub fn set(service: &str, account: &str, value: &str) -> Option<Result<(), String>> {
    if !value.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
        return Some(Err("a Keychain value must be printable ASCII".into()));
    }
    Some(call("set", service, account, Some(value))?.map(|_| ()))
}

/// `delete`: false when there was nothing to delete.
pub fn delete(service: &str, account: &str) -> Option<Result<bool, String>> {
    Some(call("delete", service, account, None)?.map(|found| found.is_some()))
}

/// The Keychain's answer, `None` (one this module did not read) as its error.
pub fn answered<T>(read: Option<Result<T, String>>) -> Result<T, String> {
    read.unwrap_or_else(|| Err("the Keychain's answer could not be read".into()))
}

/// `answered`, its failure as a command refuses with it.
pub(crate) fn asked<T>(read: Option<Result<T, String>>) -> Result<T, crate::cli::output::Failure> {
    answered(read).map_err(crate::cli::output::Failure::internal)
}

/// A Keychain failure as the command's answer: core's MesaError('internal').
pub fn failed(json: bool, message: &str) -> ExitCode {
    crate::cli::output::fail(json, "internal", message)
}
