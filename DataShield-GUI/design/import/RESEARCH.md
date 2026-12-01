# Import from other password managers — research

Status: research for v1 of "Import from…". Checked 2026-12-01.
Sources: vendor documentation where it states the format; where vendors do not publish column lists, the
open-source Bitwarden importers (`bitwarden/clients`, `libs/importer/src/importers`) are used as the
reference implementation, since they parse real exports from every vendor below. Marked **[ref]**.
Anything marked **[verify]** must be confirmed against a real export file before shipping.

## 1. Sources at a glance

| Source | Formats the official app produces today | How to export (1 line) |
|---|---|---|
| 1Password 8 | **1PUX** (zip, unencrypted), **CSV** (logins/selected fields only); 1PIF is legacy (1Password 7 only) | Desktop: File › Export › account › 1PUX or CSV |
| Bitwarden | **JSON**, **JSON (encrypted)** (account-key or password-protected), **CSV**; zip with attachments (JSON + files) | Web vault/desktop: Tools › Export vault › File format |
| LastPass | **CSV** only (encrypted export not offered) | Extension: Account › Fix a problem yourself › Advanced options › Export items |
| Dashlane | **CSV** (zip of several CSVs), **DASH** (Dashlane-encrypted, proprietary) | Web app: My account › Settings › Export data › CSV |
| KeePass 2 | **.kdbx** (native), **KeePass XML (2.x)**, **CSV** (configurable/“KeePass CSV (1.x)”), HTML | File › Export… › format |
| KeePassXC | **.kdbx**, **CSV**, **XML** (unencrypted KeePass XML), HTML | Database › Export › CSV / XML |
| Chrome / Google PM | **CSV** | chrome://password-manager/settings › Export passwords |
| Apple Passwords (macOS 15+/iOS 18+) | **CSV** | Passwords app: File › Export All Passwords to File… |
| Safari (macOS ≤14) | **CSV** (same header) | Safari › File › Export › Passwords… |
| Firefox | **CSV** | about:logins › ⋯ › Export passwords |
| NordPass | **CSV** | Settings › Export items |
| Proton Pass | **ZIP (unencrypted JSON)**, **ZIP with PGP-encrypted JSON** (`data.pgp`), **CSV** | Settings (gear) › Export tab |
| Keeper | **CSV**, **JSON**, PDF (print only) | Web vault: Settings › Export |
| Enpass 6 | **JSON**, **CSV**, .enpassbackup (encrypted, Enpass only) | File › Export › JSON / CSV |
| RoboForm | **CSV** (logins, and separate per-type CSV for identities/notes), HTML/print | Options/Settings › Data & Sync › Export |

## 2. Per-source details

### 2.1 1Password — 1PUX
Official spec: https://support.1password.com/1pux-format/

- Zip `<accountUUID>.1pux` containing `export.attributes` (JSON `{version, description:"1Password Unencrypted Export", createdAt}`), `export.data`, `files/`.
- `export.data`: `{ accounts: [ { attrs:{accountName,name,avatar,email,uuid,domain}, vaults:[ { attrs:{uuid,desc,avatar,name,type:"P"|"E"|"U"}, items:[…] } ] } ] }`.
- Item: `uuid`, `favIndex` (0 = not favourite, >0 = favourite), `createdAt`, `updatedAt` (**Unix seconds**), `state` (`active`|`archived`), `categoryUuid`, `overview`, `details`.
- `overview`: `title`, `subtitle`, `url`, `urls[{label,url}]`, `tags[string]` (also `ps`, `pbe`… password-strength noise; ignore).
- `details`: `loginFields[{value,name,type,designation}]` (type `T` text, `E` email, `U` url, `N` number, `P` password, `A` textarea, `TEL` phone; designation `username`|`password`), `notesPlain` (markdown), `password` (top-level, used by Password category 005 and some others), `sections[{title,name,fields[{title,id,value,…}]}]`, `passwordHistory[{value,time}]`, `documentAttributes{fileName,documentId,decryptedSize}`.
- Section field `value` is a one-key object; the key gives the kind: `string`, `concealed`, `totp` (otpauth URI or raw secret), `email{email_address,provider}`, `url`, `phone`, `date` (Unix s), `monthYear` (int `YYYYMM`), `creditCardNumber`, `creditCardType`, `menu`, `address{street,city,country,zip,state}`, `sshKey{privateKey,metadata{publicKey,fingerprint,keyType}}`, `reference`, `gender`, `file`. **[verify]** full list against a real export.
- Category codes (correct as listed): 001 Login, 002 Credit Card, 003 Secure Note, 004 Identity, 005 Password, 006 Document, 100 Software License, 101 Bank Account, 102 Database, 103 Driver License, 104 Outdoor License, 105 Membership, 106 Passport, 107 Reward Program, 108 Social Security Number, 109 Wireless Router, 110 Server, 111 Email Account, 112 API Credential, 113 Medical Record, 114 SSH Key, 115 Crypto Wallet. Unknown codes → custom category from the title-cased code name or "Other".
- TOTP: a section field whose value key is `totp` (one or more per item).
- Folders: none; vaults + `tags` (tags may be nested with `/`).
- Attachments: `files/<documentId>__<name>`; Document items (006) are files.
- Not importable: passkeys (not exported), sharing/vault permissions, item icons. Password history exists (`passwordHistory`) — v1 drops it.

### 2.2 1Password — CSV
1Password 8 CSV header: `Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes` **[verify]** (1Password 8 export writes these; older 7.x CSV was user-chosen columns with no header). Only logins and passwords carry data; other categories export title/notes only. Docs: https://support.1password.com/export/

### 2.3 Bitwarden — JSON / CSV
Docs: https://bitwarden.com/help/condition-bitwarden-import/ , https://bitwarden.com/help/export-your-data/

- JSON top level: `{ "encrypted": false, "folders":[{id,name}], "items":[…] }` (org export: `collections[{id,organizationId,name,externalId}]`, items have `collectionIds[]`).
- Item: `id, organizationId, folderId, type, reprompt, name, notes, favorite, fields[], login|secureNote|card|identity|sshKey, collectionIds, passwordHistory[{lastUsedDate,password}], creationDate, revisionDate, deletedDate` (ISO-8601).
- `type`: 1 login, 2 secure note, 3 card, 4 identity, 5 SSH key. Newer clients add dedicated types (bank account, passport, driver's license) behind a feature flag **[ref]** — treat unknown types as custom category, keep all scalar properties as text fields.
- `login{uris[{match,uri}], username, password, totp, passwordRevisionDate, fido2Credentials[]}`; `totp` is an otpauth URI or a bare Base32 secret (also `steam://…`).
- `card{cardholderName, brand, number, expMonth, expYear, code}`.
- `identity{title, firstName, middleName, lastName, address1..3, city, state, postalCode, country, company, email, phone, ssn, username, passportNumber, licenseNumber}`.
- `sshKey{privateKey, publicKey, keyFingerprint}`.
- `fields[{name,value,type,linkedId}]`: type 0 text, 1 hidden, 2 boolean, 3 linked (points at a login property; no value of its own — skip).
- `"encrypted": true` = encrypted export. Account-restricted: cannot be decrypted outside the account. Password-protected: also has `passwordProtected:true, salt, kdfType (0 PBKDF2-SHA256 / 1 Argon2id), kdfIterations, kdfMemory, kdfParallelism, encKeyValidation_DO_NOT_EDIT, data` where `data` is an EncString `2.<iv>|<ct>|<mac>` (AES-256-CBC + HMAC-SHA256, key stretched with HKDF-expand into enc/mac keys). See https://bitwarden.com/help/encrypted-export/.
- CSV (individual): `folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp` (correct). Org CSV: `collections,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp` (no `folder`/`favorite`). `type` is `login` or `note`; `fields` is newline-separated `name: value`; `login_uri` may hold several URIs comma-separated. CSV only covers logins and notes.
- Not importable: attachments (only in the zip export), passkeys (`fido2Credentials` — dropped), password history (v1 drops), collections permissions.

### 2.4 LastPass — CSV
Header: `url,username,password,totp,extra,name,grouping,fav` (correct). **[ref]** Docs: https://support.lastpass.com/s/document/export-vault-items (fetch failed during research; header from reference importer and current exports).
- Secure notes: `url` = `http://sn`; `extra` holds the note. Typed notes begin `NoteType:<Type>` then `Key:Value` lines (e.g. `NoteType:Credit Card`, `Name on Card:`, `Number:`, `Security Code:`, `Expiration Date:` "Month,Year", `Notes:` last and multi-line). Types: Credit Card, Bank Account, Address, Driver's License, Passport, Social Security, Insurance, Health Insurance, Membership, Wi-Fi Password, Email Account, Instant Messenger, Database, Server, Software License, SSH Key, Custom_<id>.
- `grouping` = folder path (`\` separated; shared folders start `Shared-`). `fav` = `1`/`0`. `totp` = Base32 secret.
- No timestamps, no attachments (exports reference them but not content), no password history, no passkeys.

### 2.5 Dashlane — CSV zip
Docs: https://support.dashlane.com/hc/articles/202625092 (export), https://support.dashlane.com/hc/articles/32905278138002 (2FA/otpSecret).
- Zip (or folder) of: `credentials.csv`, `securenotes.csv`, `payments.csv`, `ids.csv`, `personalInfo.csv`, plus newer exports may contain `wifi.csv` / secrets **[verify]**. User may also pick a single CSV.
- `credentials.csv`: `username,username2,username3,title,password,note,url,category,otpUrl` (newer; older exports `otpSecret`). **[ref]** Accept both.
- `securenotes.csv`: `title,note`.
- `payments.csv`: `type,account_name,account_holder,cc_number,code,expiration_month,expiration_year,routing_number,account_number,country,issuing_bank` (+`name`). `type` `payment_card` or `bank`.
- `ids.csv`: `type,number,name,issue_date,expiration_date,place_of_issue,state` (`type` passport / driver_license / id_card / social_security / tax_number).
- `personalInfo.csv`: `type,title,first_name,middle_name,last_name,login,date_of_birth,place_of_birth,email,email_type,item_name,phone_number,address,country,state,city,zip,address_recipient,address_building,address_apartment,address_floor,address_door_code,job_title,url`.
- `category` = Dashlane collection/category name (use as tag/folder). No favourites, no timestamps, no attachments, no passkeys.

### 2.6 KeePass 2 XML / KDBX
Format: https://keepass.info/help/base/importexport.html , https://keepass.info/help/kb/kdbx.html
- `<KeePassFile><Meta/><Root><Group>` nested `Group{UUID,Name,Notes,IconID,Times,Entry*,Group*}`.
- `Entry{UUID,IconID,Tags,Times,String*,Binary*,AutoType,History}`; `String{Key,Value}`, `Value@ProtectInMemory="True"` marks secret (in plain XML export the value is plaintext; in an XML generated from KDBX inner stream the attribute `Protected="True"` means XOR-stream encoded — only the KDBX path has that).
- Standard keys: `Title, UserName, Password, URL, Notes`; anything else is a custom field.
- `Times{CreationTime, LastModificationTime, LastAccessTime, ExpiryTime, Expires, UsageCount, LocationChanged}` — ISO-8601 in XML export (KDBX4 inner XML uses base64 of seconds since 0001-01-01).
- TOTP: KeePass 2.47+ uses `TimeOtp-Secret-Base32` (also `TimeOtp-Secret`, `-Secret-Hex`, `-Secret-Base64`, `TimeOtp-Length`, `TimeOtp-Period`, `TimeOtp-Algorithm`) https://keepass.info/help/base/placeholders.html#otp ; KeePassXC uses `otp` = otpauth URI (legacy `TOTP Seed`/`TOTP Settings`).
- Favourites: none (KeePassXC has none; some users tag "favorite"). Tags: `Tags` (`;`/`,` separated). Groups = folders; recycle bin group (`Meta/RecycleBinUUID`) must be skipped.
- History: `Entry/History/Entry*` (drop). Attachments: `Binary{Key,Value Ref}` → `Meta/Binaries` (drop in v1).

### 2.7 KeePass CSV / KeePassXC CSV
- KeePass 2 "KeePass CSV (1.x)": `"Account","Login Name","Password","Web Site","Comments"` **[verify]**; generic CSV export is user-configured.
- KeePassXC CSV: `"Group","Title","Username","Password","URL","Notes","TOTP","Icon","Last Modified","Created"` (TOTP = otpauth URI; times ISO-8601; Group is `Root/Sub` path). https://keepassxc.org/docs/KeePassXC_UserGuide#_exporting_databases

### 2.8 Chrome / Google Password Manager
Header: `name,url,username,password,note` (correct; `note` added 2023; older files lack it). https://support.google.com/chrome/answer/95606 . No TOTP, timestamps, folders, favourites. Passkeys not exportable.

### 2.9 Apple Passwords / Safari
Header: `Title,URL,Username,Password,Notes,OTPAuth` (correct for Passwords app and Safari ≥15 export). `OTPAuth` = otpauth URI. https://support.apple.com/guide/passwords/import-and-export-passwords-mchl2b4f3d23/mac (export page), Safari: https://support.apple.com/guide/safari/import-bookmarks-and-passwords-ibrw1015/mac . Passkeys, Wi-Fi networks, shared groups, verification-code history are not exported. No timestamps/favourites.

### 2.10 Firefox
Header: `"url","username","password","httpRealm","formActionOrigin","guid","timeCreated","timeLastUsed","timePasswordChanged"` (correct; times are ms since epoch). https://support.mozilla.org/kb/export-login-data-firefox . Skip `url == chrome://FirefoxAccounts`. No notes/TOTP.

### 2.11 NordPass
Header **[ref]**: `name,url,additional_urls,username,password,note,cardholdername,cardnumber,cvc,pin,expirydate,zipcode,folder,full_name,phone_number,email,address1,address2,city,country,state,type,custom_fields` (`additional_urls` and `custom_fields` are JSON arrays; custom field `{label,type:"text"|"hidden"|"date"…,value}`; `type` = `password`, `credit_card`, `note`, `identity`, empty = folder row). https://support.nordpass.com/hc/en-us/articles/360002611957 . No TOTP column **[verify]** (NordPass 2FA codes not exported), no favourites, no timestamps, no attachments/passkeys.

### 2.12 Proton Pass
Docs: https://proton.me/support/pass-export
- Unencrypted zip: `Proton Pass/data.json`; encrypted zip: `Proton Pass/data.pgp` (OpenPGP symmetric, passphrase → JSON).
- `data.json`: `{version, userId, encrypted:false, vaults:{<shareId>:{name,description,display{color,icon},items[]}}}` — **vaults is an object keyed by id, not an array**.
- Item: `itemId, shareId, state (1 active, 2 trashed), aliasEmail, contentFormatVersion, createTime, modifyTime (Unix s), pinned (bool), shareCount, files[]`, `data{metadata{name,note,itemUuid}, extraFields[], type, content}`.
- `type`: `login, alias, creditCard, note, identity, custom, sshKey, wifi` (correct).
- login content: `itemEmail, itemUsername, password, urls[], totpUri, passkeys[]`. creditCard: `cardholderName, cardType, number, verificationNumber, expirationDate (YYYY-MM), pin`. identity: `fullName, email, phoneNumber, firstName, middleName, lastName, birthdate, gender, organization, streetAddress, zipOrPostalCode, city, stateOrProvince, countryOrRegion, …, passportNumber, licenseNumber, socialSecurityNumber, website, extraSections[]…`. sshKey: `privateKey, publicKey, fingerprint, sections[]`. wifi: `ssid, password, security (0 unspec,1 WPA,2 WPA2,3 WPA3,4 WEP), sections[]`. custom: `sections[{sectionName,sectionFields[]}]`.
- `extraFields[{fieldName,type:"text"|"hidden"|"timestamp"|"totp", data{content|timestamp|totpUri}}]`.
- CSV **[ref/verify]**: `type,name,url,email,username,password,note,totp,createTime,modifyTime,vault`.
- Not importable: passkeys, aliases (keep as login with alias email, no alias management), file attachments.

### 2.13 Keeper
Docs: https://docs.keeper.io/en/user-guides/export-and-reports/vault-export
- CSV (no header): `Folder,Title,Login,Password,Website Address,Notes,Shared Folder,` then pairs `CustomFieldName,Value,…`. Column 7 is shared folder. Custom pair `TFC:Keeper` = otpauth URI. Typed records (passport, bank, driver's license…) flatten into pairs.
- JSON: `{shared_folders[{path,…permissions}], records[{uid,title,login,password,login_url,notes,last_modified,custom_fields{<"$type:label">:value},folders[{folder|shared_folder,can_edit,can_share}],$type,schema}]}`. TOTP in `custom_fields["$oneTimeCode"]` / `"TFC:Keeper"`. Typed records have `$type` (`login`, `bankCard`, `bankAccount`, `passport`, `driverLicense`, `sshKeys`, `wifiCredentials`, `encryptedNotes`, `serverCredentials`, `databaseCredentials`, `softwareLicense`, `membership`, `address`, `contact`, `birthCertificate`, `healthInsurance`, `photo`, `file`, `general`).
- No favourites, no attachments, no passkeys.

### 2.14 Enpass
Docs: https://support.enpass.io/app/import_export/exporting_data.htm
- JSON: `{folders[{uuid,title,parent_uuid,icon,updated_at}], items[…]}`.
- Item: `uuid, title, subtitle, note, category, template_type, favorite (0/1), archived, trashed, createdAt, updated_at (Unix s), folders[uuid], icon, fields[], attachments[]`.
- `category`: `login, creditcard, note, identity, password, finance, license, travel, computer, misc, …` (`template_type` gives the detailed template e.g. `finance.bankaccount`, `travel.passport`, `computer.wifi`).
- `fields[{uid,label,type,value,sensitive(0/1),order,deleted,history[]}]`; types `text,password,pin,numeric,date,email,url,phone,username,totp,multiline,ccName,ccNumber,ccCvc,ccPin,ccExpiry,ccBankname,ccTxnpassword,ccType,ccValidfrom,section,.Android#`. `totp` field = Base32 secret or otpauth URI. Skip `deleted==1`, `section`, `.Android#`.
- CSV: no fixed header — each row `Title, Field label, Value, Field label, Value, …, Note` **[verify]**; best-effort only.

### 2.15 RoboForm
Header: `Name,Url,MatchUrl,Login,Pwd,Note,Folder,RfFieldsV2` (correct; older exports `Rf_fields`). `RfFieldsV2` entries are `name,?,?,type,value` comma-joined, extra entries spill into additional columns; type `pwd` = secret; `TOTP KEY$` = TOTP secret. Folder starts with `/`. https://help.roboform.com/hc/en-us/articles/115005712727 . No timestamps/favourites/attachments.

## 3. Decision for v1

| Source | Formats supported in v1 | Not in v1 |
|---|---|---|
| Bitwarden | JSON (unencrypted), JSON password-protected (feasible, see below), CSV (individual + org) | account-restricted encrypted JSON (impossible), zip attachments |
| 1Password | 1PUX, CSV | 1PIF (legacy; offer later) |
| LastPass | CSV | — |
| Dashlane | CSV zip, single CSV (detected by header) | DASH |
| KeePass / KeePassXC | KeePass 2 XML, KeePassXC CSV, KeePass CSV (1.x), .kdbx (password only, no key file) | see below |
| Chrome / Google | CSV | — |
| Apple Passwords / Safari | CSV | — |
| Firefox | CSV | — |
| NordPass | CSV | — |
| Proton Pass | ZIP or bare `data.json`, CSV | PGP-encrypted zip (feasible later) |
| Keeper | CSV, JSON | — |
| Enpass | JSON, CSV (best effort) | .enpassbackup |
| RoboForm | CSV | — |

**KDBX crates (crates.io, checked 2026-12-01)**

| Crate | Latest | Last release | KDBX4 / Argon2 | Status |
|---|---|---|---|---|
| `keepass` (sseemayer/keepass-rs) | 0.18.5 | 2026-11-30 | KDBX3 + KDBX4 read, Argon2d/Argon2id, ChaCha20/AES, key files; KDBX4 write behind `save_kdbx4` | active, ~1M downloads |
| `kdbx-rs` | 0.5.2 | 2024-10-08 | KDBX4 read/write, Argon2 | quiet for 2 years |
| `keepass-db` | 0.0.2 | 2023-10-01 | partial | abandoned |

Decision: `.kdbx` is read directly in v1 with `keepass` 0.18 behind the core's `kdbx` feature (the GUI turns it on): KDBX 3.1/4, AES-KDF and Argon2d/id, password only. Key files and challenge-response keys are not supported: such databases are exported to XML first (KeePass: File › Export › KeePass XML (2.x); KeePassXC: Database › Export › XML). The crate still breaks its API between minors, so it is pinned to 0.18.

**Encrypted exports**
- Bitwarden password-protected JSON: feasible. Derive with PBKDF2-SHA256 (`kdfIterations`) or Argon2id (`kdfMemory` MiB, `kdfIterations`, `kdfParallelism`, salt = `salt` string hashed per Bitwarden spec), HKDF-expand to 32-byte enc + mac keys, verify `encKeyValidation_DO_NOT_EDIT`, decrypt `data` (AES-256-CBC, HMAC-SHA256 over iv||ct). Crates: `pbkdf2`, `argon2`, `hkdf`, `aes`+`cbc`, `hmac` (RustCrypto). Medium effort; v1 optional.
- Bitwarden account-restricted encrypted JSON: not feasible (key is the account's vault key). Ask the user to re-export.
- Proton Pass PGP zip: feasible with `sequoia-openpgp` or `pgp` (rPGP) — symmetric (SKESK) decryption with passphrase. Adds a heavy dependency; v1 asks for the unencrypted zip, later version.

## 4. Mappings to DataShield

Conventions: field keys `username, email, password, totp, url, notes` (notes last); card `cardholder, brand, number, expiry (MM/YYYY), cvv, pin`; identity `full_name, birth_date, document_number, …`; wifi `ssid, password, security`; ssh_key `private_key, public_key, passphrase`. Custom fields keep their label: kind `text`, or `password` + secret when hidden. Extra URLs become additional `url` fields. Folders/tags/collections are not modelled in v1 — keep the folder path as a text field `folder` (decision: kept, as a non-secret text field labelled "Folder" placed before the notes; a nested path is joined with `/`). Timestamps → `created_at`/`modified_at`; when absent, import time.

### 4.1 Bitwarden JSON
| Source | Category | Key / kind | Secret |
|---|---|---|---|
| type 1 | login | | |
| login.username | login | username / username (email kind if contains `@`? no — keep username) | no |
| login.password | login | password / password | yes |
| login.totp | login | totp / totp | yes |
| login.uris[].uri | login | url / url (one per URI) | no |
| type 2 | note | notes / note | no |
| type 3 card.cardholderName | credit_card | cardholder / text | no |
| card.brand | credit_card | brand / text | no |
| card.number | credit_card | number / card_number | yes |
| card.expMonth+expYear | credit_card | expiry / expiry (MM/YYYY) | no |
| card.code | credit_card | cvv / pin | yes |
| type 4 identity.* | identity | first+middle+last → full_name / text; email/email; phone/phone; address lines/text; ssn, passportNumber, licenseNumber → document fields / text (secret for ssn) | ssn yes |
| type 5 sshKey.privateKey | ssh_key | private_key / note | yes |
| sshKey.publicKey / keyFingerprint | ssh_key | public_key / note, fingerprint / text | no |
| fields[] type 0 / 2 | same | label / text ("true"/"false" for 2) | no |
| fields[] type 1 | same | label / password | yes |
| fields[] type 3 | — | skipped | |
| notes | same | notes / note | no |
| favorite, creationDate, revisionDate | item | favorite, created_at, modified_at | |
Bitwarden CSV: same mapping; `type=note` → note; `fields` lines `name: value` → text fields.

### 4.2 1Password 1PUX / CSV
| Source | Category | Key / kind | Secret |
|---|---|---|---|
| 001 Login / 005 Password | login | | |
| loginFields designation=username | login | username / username (email if type `E`) | no |
| loginFields designation=password, or details.password | login | password / password | yes |
| overview.url, urls[] | login | url / url | no |
| section field value.totp | any | totp / totp | yes |
| 002 Credit Card: cardholder, type, ccnum, expiry (monthYear YYYYMM→MM/YYYY), cvv, pin | credit_card | cardholder, brand, number/card_number, expiry/expiry, cvv/pin, pin/pin | number, cvv, pin yes |
| 003 Secure Note | note | notesPlain → notes / note | no |
| 004 Identity | identity | firstname+lastname → full_name; birthdate → birth_date/date; email, phone, address | no |
| 106 Passport, 103 Driver License, 108 SSN | custom "Passports" / "Driver licences" / "Social security" | number → document_number / text (secret for SSN) | SSN yes |
| 109 Wireless Router | wifi | network_name→ssid, wireless_password→password, wireless_security→security | password yes |
| 114 SSH Key | ssh_key | private_key (sshKey.privateKey) / note, public_key from metadata | private yes |
| 111 Email Account | email | username/email, password, server fields as text | password yes |
| 112 API Credential | api_key | credential → password kind secret, username, hostname/url | credential yes |
| 100,101,102,104,105,107,110,113,115 | custom ("Software licences", "Bank accounts", "Databases", "Outdoor licences", "Memberships", "Reward programmes", "Servers", "Medical records", "Crypto wallets") | each section field: string→text, concealed→password, email→email, url→url, phone→phone, date→date, monthYear→expiry, creditCardNumber→card_number, menu→text | concealed yes |
| 006 Document | note (file not imported; note "attachment not imported") | | |
| notesPlain | any | notes / note | no |
| favIndex>0, createdAt, updatedAt | favorite, created_at, modified_at | | |
| state archived | import (flag in report) or skip — user option | | |
CSV: Title→title, Url→url, Username→username, Password→password, OTPAuth→totp, Favorite→favorite, Notes→notes, Tags/Archived ignored → login.

### 4.3 LastPass CSV
| Source | Category | Key / kind | Secret |
|---|---|---|---|
| url≠`http://sn` | login | url/url, username/username, password/password, totp/totp, extra→notes/note | password, totp |
| name / fav | | title / favorite | |
| `http://sn`, no NoteType | note | extra → notes | no |
| NoteType:Credit Card | credit_card | Name on Card→cardholder, Type→brand, Number→number, Security Code→cvv, Expiration Date→expiry | number, cvv |
| NoteType:Wi-Fi Password | wifi | SSID→ssid, Password→password, Connection Type/Authentication→security | password |
| NoteType:SSH Key | ssh_key | Private Key, Public Key, Passphrase | private, passphrase |
| NoteType:Email Account | email | Username, Password, Server… | password |
| NoteType:Passport / Driver's License / Social Security / Bank Account / Software License / Database / Server / Membership / Insurance / Health Insurance / Address / Instant Messenger / Custom_* | custom category named after NoteType (pluralised UI names) | each Key:Value → text; keys containing Password/PIN/Number for SSN/account → password + secret | as stated |

### 4.4 Dashlane
| File / column | Category | Key / kind | Secret |
|---|---|---|---|
| credentials: username, username2/3 | login | username / username (extra ones as text "Username 2") | no |
| password / url / otpUrl or otpSecret / note / title | login | password, url, totp, notes, title | password, totp |
| securenotes: title,note | note | notes | no |
| payments type=payment_card | credit_card | account_holder→cardholder, cc_number→number, code→cvv, expiration_month/year→expiry, issuing_bank→text | number, cvv |
| payments type=bank | custom "Bank accounts" | account_name, account_holder, account_number (secret), routing_number, issuing_bank, country | account_number |
| ids | custom "Passports" / "Driver licences" / "ID cards" / "Social security" / "Tax numbers" | number→document_number (secret for SSN/tax), name→full_name, issue_date/expiration_date→date, place_of_issue/state→text | as stated |
| personalInfo | identity | first+middle+last→full_name, date_of_birth→birth_date, email, phone_number, address fields | no |

### 4.5 KeePass XML / CSV
| Source | Category | Key / kind | Secret |
|---|---|---|---|
| Entry | login (note if only Title+Notes) | | |
| Title | title | | |
| UserName | login | username (email kind if valid e-mail) | no |
| Password | login | password | yes |
| URL | login | url | no |
| `otp` / `TimeOtp-Secret-Base32` (+Length/Period/Algorithm → build otpauth URI) | login | totp | yes |
| other String | same | label / text, or password if ProtectInMemory=True | per flag |
| Notes | same | notes | no |
| Times CreationTime / LastModificationTime | created_at / modified_at | | |
| Group path | folder text (see open question) | | |
KeePassXC CSV: Title, Username, Password, URL, Notes, TOTP, Created, Last Modified, Group — same mapping.

### 4.6 Browser CSVs (login only)
| Source columns | DataShield |
|---|---|
| Chrome `name,url,username,password,note` | title, url/url, username, password (secret), notes |
| Apple/Safari `Title,URL,Username,Password,Notes,OTPAuth` | title, url, username, password (secret), notes, totp (secret) |
| Firefox `url,username,password,…,timeCreated,timePasswordChanged` | title = host of url, url, username, password (secret); created_at = timeCreated, modified_at = timePasswordChanged (ms) |

### 4.7 NordPass CSV
| type | Category | Mapping |
|---|---|---|
| password | login | name→title, url+additional_urls→url, username, password (secret), note→notes |
| credit_card | credit_card | cardholdername, cardnumber→number (secret), cvc→cvv (secret), pin (secret), expirydate→expiry |
| identity | identity | full_name, email, phone_number, address1/2, city, state, zipcode, country |
| note | note | note |
| custom_fields | label / text, hidden → password secret, date → date |

### 4.8 Proton Pass
| data.type | Category | Mapping |
|---|---|---|
| login | login | itemUsername→username, itemEmail→email/email, password (secret), urls[]→url, totpUri→totp (secret) |
| alias | login | aliasEmail→email (note "alias" in report) |
| creditCard | credit_card | cardholderName, number (secret), verificationNumber→cvv (secret), expirationDate YYYY-MM→expiry MM/YYYY, pin (secret) |
| note | note | metadata.note |
| identity | identity | fullName, birthdate→birth_date, email, phoneNumber, address, passportNumber/licenseNumber/socialSecurityNumber→document fields |
| sshKey | ssh_key | privateKey (secret), publicKey, fingerprint |
| wifi | wifi | ssid, password (secret), security enum → WPA/WPA2/WPA3/WEP |
| custom | custom (category "Other" or section name) | sections fields as extraFields |
| extraFields text/hidden/timestamp/totp | label / text, password (secret), date, totp (secret) |
| metadata.name / note, pinned, createTime, modifyTime | title, notes, favorite, created_at, modified_at |
| state 2 (trashed) | skip |

### 4.9 Keeper
| Source | Category | Mapping |
|---|---|---|
| Title / Login / Password / Website Address / Notes | login | title, username, password (secret), url, notes |
| `TFC:Keeper` / `$oneTimeCode` | login | totp (secret) |
| `$type` bankCard | credit_card | cardholder, number, expiry, cvv, pin |
| passport / driverLicense | custom "Passports" / "Driver licences" | document_number, dates |
| sshKeys / wifiCredentials / encryptedNotes | ssh_key / wifi / note | |
| bankAccount, softwareLicense, databaseCredentials, serverCredentials, membership, healthInsurance … | custom by type | |
| other custom pairs | label / text (secret if name contains password/pin/secret — heuristic) | |
| last_modified (JSON) | modified_at | |

### 4.10 Enpass JSON
| Source | Category | Mapping |
|---|---|---|
| category login / password | login | |
| creditcard | credit_card | ccName→cardholder, ccType→brand, ccNumber→number, ccExpiry→expiry, ccCvc→cvv, ccPin→pin |
| note | note | |
| identity | identity | |
| template_type `computer.wifi` / `computer.ssh`? **[verify]** / `travel.passport` / `finance.bankaccount` / `license.*` | wifi / ssh_key / custom | |
| other categories | custom (Title-cased category) | |
| field type → kind | text→text, password→password, pin→pin, numeric→number, date→date, email→email, url→url, phone→phone, username→username, totp→totp, multiline→note, ccNumber→card_number, ccExpiry→expiry | secret = `sensitive==1` (password, pin, totp, ccNumber, ccCvc always secret) |
| note, favorite, createdAt, updated_at | notes, favorite, created_at, modified_at | |
| trashed==1 / archived==1 | skip / import | |

### 4.11 RoboForm CSV
| Column | Mapping |
|---|---|
| Name, Url, Login, Pwd, Note | title, url, username, password (secret), notes → login |
| MatchUrl | second url if different |
| RfFieldsV2 `TOTP KEY$` | totp (secret) |
| RfFieldsV2 other | label / text, `pwd` → password secret |
| no Url and no Pwd | note |

## 5. Never imported (all sources)
Attachments / documents (file contents), passkeys (no vendor exports them except Bitwarden JSON `fido2Credentials`, which is dropped), password history, sharing / vault permissions / collections membership, item icons, autofill settings and match rules (Bitwarden `match`, RoboForm `MatchUrl` behaviour, KeePass AutoType), trashed items, Proton aliases' forwarding, Keeper shared-folder permissions. The import report lists counts of each skipped kind.

## 6. References
- 1Password 1PUX: https://support.1password.com/1pux-format/ ; export: https://support.1password.com/export/
- Bitwarden: https://bitwarden.com/help/condition-bitwarden-import/ , https://bitwarden.com/help/export-your-data/ , https://bitwarden.com/help/encrypted-export/
- Proton Pass export: https://proton.me/support/pass-export
- Dashlane: https://support.dashlane.com/hc/articles/32905278138002
- KeePass: https://keepass.info/help/base/importexport.html , https://keepass.info/help/base/placeholders.html#otp
- KeePassXC: https://keepassxc.org/docs/KeePassXC_UserGuide
- Firefox: https://support.mozilla.org/kb/export-login-data-firefox
- Chrome: https://support.google.com/chrome/answer/95606
- Keeper: https://docs.keeper.io/en/user-guides/export-and-reports/vault-export
- Enpass: https://support.enpass.io/app/import_export/exporting_data.htm
- Reference importers: https://github.com/bitwarden/clients/tree/main/libs/importer/src/importers
- crates.io: https://crates.io/crates/keepass , https://crates.io/crates/kdbx-rs , https://crates.io/crates/keepass-db
