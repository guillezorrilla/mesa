//! lib/secret-store.ts's `keychainStore` reads: the login Keychain's generic passwords through
//! osascript, the binary every Mesa item trusts. Only whether an item is there is answered here: a
//! value goes to the original, so no secret passes through the front door.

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

/// Whether the item is there: `Some(false)` for errSecItemNotFound, `Some(true)` for one found,
/// `None` when osascript fails or answers anything else, for the original to report.
pub fn has(service: &str, account: &str) -> Option<bool> {
    let args = ["-l", "JavaScript", "-e", KEYCHAIN, "get", service, account];
    let ran = crate::process::run("/usr/bin/osascript", &args, 60)?;
    if !ran.ok {
        return None;
    }
    let out = ran.stdout.strip_suffix('\n').unwrap_or(&ran.stdout);
    match out.split(' ').next()? {
        "0" => Some(true),
        "-25300" => Some(false),
        _ => None,
    }
}

/// None of `accounts` has an item in `service`; `None` when one does, or a read fails.
pub fn none_of(service: &str, accounts: &[&str]) -> Option<()> {
    for account in accounts {
        if has(service, account)? {
            return None;
        }
    }
    Some(())
}
