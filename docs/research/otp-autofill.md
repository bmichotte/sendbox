# One-time code AutoFill from Sendbox

Research note, November 2026. At the time of writing, macOS 27 and Windows 11 25H2 are current. Sendbox supports macOS 13+ and Windows 10/11 x64.

Labels used below:

- **Documented**: stated by the source cited inline.
- **Inference**: my reading of documented facts. Not stated by any source.
- **Unverified**: I could not find a primary source. It needs a hands-on check.

## The question

A developer tests a web app in a browser, usually on `http://localhost:<port>` or a local dev domain. The app sends a verification Email with a one-time code (OTP), and Sendbox captures it. Safari on macOS already offers codes that arrive in Mail.app and Messages directly in AutoFill.

Can Sendbox do the same, and get a captured code offered or filled into the page that is waiting for it? What does each OS and browser let a third-party app do, and what does each option cost?

## TL;DR

- **Not possible: feeding Safari's built-in code AutoFill directly.** Apple documents only two sources, Messages and Mail, and has no API that lets an app add a code.
- **Not possible: any OS-level AutoFill on Windows.** The only third-party plugin API Windows has is for passkeys.
- **Not relevant: WebOTP.** It only supports SMS.
- **Viable everywhere: a browser extension.** A Chromium extension (Chrome and Edge) plus a Firefox extension that talk to Sendbox over loopback HTTP is the only cross-platform mechanism that can tell a page is waiting, through a focused `autocomplete="one-time-code"` field. It needs no change to the Tauri bundle.
- **Viable on macOS only, at high build cost:**
  - **A credential provider extension** (macOS 15+) puts "Sendbox" into Safari's one-time-code AutoFill menu.
  - **A Safari Web Extension** does the same job as the Chromium extension, inside Safari.
  - Both mean shipping a sandboxed `.appex` that Tauri's bundler can neither build nor sign.
- **Promising but undocumented: a local IMAP server that Mail.app subscribes to.** Apple documents that Mail is the intake path for emailed codes, but documents none of the rules (account type, timing, matching on `localhost`).
- **Baseline fallback: copy to clipboard and show a notification.** It is cheap, and it never knows whether a field is waiting.

| Mechanism | macOS | Windows | Browsers covered | User setup | Build and distribution effort for Sendbox (Tauri) | Reacts to a waiting field? |
| --- | --- | --- | --- | --- | --- | --- |
| 1. Feed Safari's built-in code AutoFill directly | No API | n/a | — | — | Dead end | The system does, but Sendbox can't feed it |
| 2. Credential provider extension (OTP) | 15+ | No equivalent | Safari and native apps. Chrome and Firefox: unverified, probably not | Turn Sendbox on in System Settings › General › AutoFill & Passwords (one of at most 3 providers) | High: Swift `.appex` built with Xcode, App Sandbox, AutoFill entitlement and provisioning profiles, signed outside Tauri's bundler | Pull only: called when the person picks Sendbox in a focused OTP field, so it can return the newest code at that moment |
| 3. Local IMAP server + Mail.app | 14+ | No equivalent | Safari (documented). Chrome and others on 26+ (user reports, varies by version) | Add an IMAP account in Mail (by hand or with a configuration profile). Mail may need to be running (unverified) | High in `sendbox-core` (an IMAP server). Nothing in the bundle | Yes, the system does it. Undocumented for Mail |
| 4. Windows OS-level OTP AutoFill | n/a | None found | — | — | Dead end | — |
| 5a. Chromium + Firefox extension, loopback HTTP | Yes | Yes | Chrome, Edge, other Chromium browsers, Firefox | Install the extension from each store | Medium: a JS extension, an HTTP endpoint in core, three store listings. Nothing in the Tauri bundle | Yes: a content script sees focus on a one-time-code field |
| 5b. Safari Web Extension | Safari 14+ | n/a | Safari | Turn it on in Safari › Settings › Extensions and grant site access | High: same `.appex` and signing work as row 2, plus an Xcode project | Yes |
| 6. WebOTP | n/a | n/a | Chrome on Android (desktop Chrome only relays from an Android phone) | — | Dead end: SMS only | The page asks, but no third-party hook exists |
| 7. Clipboard + notification | Yes | Yes. Windows 11 toasts may add a "copy code" button | Any | None | Low: Tauri plugins | No |

## 1. Safari / macOS built-in code AutoFill

### Documented

- **The field.** A web page asks for a code with `<input autocomplete="one-time-code">` ([Apple: Enabling Password AutoFill on an HTML input element](https://developer.apple.com/documentation/security/enabling-password-autofill-on-an-html-input-element)). The token is defined in HTML as "One-time code used for verifying user identity" ([WHATWG HTML, autofill](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#attr-fe-autocomplete-one-time-code)). The AppKit equivalent is `NSTextContentType.oneTimeCode`, macOS 11+ ([Apple](https://developer.apple.com/documentation/appkit/nstextcontenttype/onetimecode)).
- **Where codes come from: Messages.** Security Code AutoFill shipped in iOS 12 and macOS Mojave. On a Mac, Text Message Forwarding pushes incoming SMS from the iPhone, and Safari offers the code "with a single click in Safari's completion UI" ([WWDC18 session 204](https://developer.apple.com/videos/play/wwdc2018/204/); [Safari User Guide: Autofill security codes from your iPhone](https://support.apple.com/guide/safari/ibrwa4a6c6c6/mac)).
- **Where codes come from: Mail.** In macOS Sonoma, "the one-time verification codes received in Mail will now autofill in Safari" ([Apple Newsroom, June 2023](https://www.apple.com/newsroom/2023/06/macos-sonoma-brings-new-capabilities-for-elevating-productivity-and-creativity/)).
- **How a code is detected.** "iOS and macOS use data detector heuristics… looking for words like code or passcode in proximity to the actual code string" ([WWDC18 204](https://developer.apple.com/videos/play/wwdc2018/204/)).
- **How long a code is offered.** For SMS, the QuickType bar "shows the code for up to three minutes after it has been received. If a security code arrives while the text input view is selected, the system pushes the incoming code to the QuickType bar" ([Apple: About the Password AutoFill workflow](https://developer.apple.com/documentation/security/about-the-password-autofill-workflow)). That article is about iOS.
- **Domain-bound codes.** iOS 14 and macOS Big Sur added these. The last line of the SMS is `@example.com #123456`, optionally followed by `%iframe-domain`. AutoFill then "only suggests a domain-bound code… when the website they're browsing in Safari… matches the domain" ([Apple: Enabling AutoFill for domain-bound SMS codes](https://developer.apple.com/documentation/security/enabling-autofill-for-domain-bound-sms-codes)).
- **The WICG version of that format.** The WICG draft defines the same format for SMS only. It builds the bound origin as `("https", host)` and says assistance "is only available in secure contexts" ([WICG: Origin-bound one-time codes delivered via SMS](https://wicg.github.io/sms-one-time-codes/)). It marks the embedded host with `@`, where Apple uses `%`.
- **Third-party browsers.** Apple says that "on Mac, you can use AutoFill on supported third-party browsers by enabling an extension" ([Apple Support 120758](https://support.apple.com/en-us/120758)).
- **macOS 27 adds a consumer API, `ASDeliveredVerificationCodesManager`.** It "allows interacting with one-time codes delivered to the system", which "may be delivered from many different sources, for example, email or SMS" ([Apple](https://developer.apple.com/documentation/authenticationservices/asdeliveredverificationcodesmanager)).
  - Its `oneTimeCodes(preferredDuration:anchor:)` streams received codes, and "only enabled credential providers may call this method" ([Apple](https://developer.apple.com/documentation/authenticationservices/asdeliveredverificationcodesmanager/onetimecodes(preferredduration:anchor:)-6x2k6)).
  - Each `ASVerificationCode` has a `code`, a `domain` ("if one exists"), `embeddedDomains`, and a `timestamp` ("when the message was received by the device") ([Apple](https://developer.apple.com/documentation/authenticationservices/asverificationcode)).
  - The API only reads codes. No method adds a code.

### Inference

- **There is no supported way to hand Safari a code.** The documented sources are Messages and Mail. The AuthenticationServices APIs that touch codes either *provide* them through a credential provider extension (section 2) or *read* system-delivered codes (`ASDeliveredVerificationCodesManager`). Neither lets an app put a code into the system's pool. The two indirect routes are therefore section 2 (be a provider) and section 3 (deliver through Mail).
- **An origin-bound code can't target `http://localhost:3000`.** The WICG parser always builds an `https` origin with no port. Whether Apple's matching of non-bound emailed codes on `localhost` follows the same rule is undocumented.
- **The system does react to a waiting field.** It pushes a code that arrives while a code field is focused (documented for iOS, assumed on macOS).

### Unverified

- **Third-party browsers on macOS 26 and later.** Users report that macOS Tahoe offers Messages codes in Chrome, Brave and others with a "Fill code" popup, that it regressed in later 26.x builds, and that it depends on a hidden `NSAutoFillHeuristicControllerEnabled` default ([Apple Community thread, Oct–Nov 2025](https://discussions.apple.com/thread/256153253)). These are user reports, not Apple documentation.
- **Codes from third-party apps.** Press coverage says iOS 26 also takes codes from third-party apps ([9to5Mac](https://9to5mac.com/2025/08/20/apples-killer-one-time-code-autofill-feature-gets-even-better-in-ios-26/), [MacRumors](https://www.macrumors.com/2025/06/12/ios-26-macos-tahoe-expand-one-time-code-autofill/)). I found no Apple source, and nothing about the mechanism (for example, notifications) or about macOS.

## 2. Credential provider extension supplying one-time codes (macOS 15+)

### Documented

- **The types are macOS 15.0+.** These are `ASOneTimeCodeCredential` (`init(code:)`), `ASOneTimeCodeCredentialIdentity` (`init(serviceIdentifier:label:recordIdentifier:)`, saved "into ASCredentialIdentityStore"), `ASOneTimeCodeCredentialRequest`, `prepareOneTimeCodeCredentialList(for:)`, and `completeOneTimeCodeRequest(using:)` ([Apple: ASOneTimeCodeCredential](https://developer.apple.com/documentation/authenticationservices/asonetimecodecredential), [ASOneTimeCodeCredentialIdentity](https://developer.apple.com/documentation/authenticationservices/asonetimecodecredentialidentity), [ASOneTimeCodeCredentialRequest](https://developer.apple.com/documentation/authenticationservices/asonetimecodecredentialrequest), [completeOneTimeCodeRequest](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderextensioncontext/completeonetimecoderequest(using:completionhandler:))). Sendbox supports macOS 13+, so this would be a feature for 15+ only.
- **Declaring OTP support.** Add `ProvidesOneTimeCodes = true` under `NSExtension › NSExtensionAttributes › ASCredentialProviderExtensionCapabilities` ([Apple: Providing one-time passcodes to AutoFill](https://developer.apple.com/documentation/authenticationservices/providing-one-time-passcodes-to-autofill); [capabilities key](https://developer.apple.com/documentation/bundleresources/information-property-list/nsextension/nsextensionattributes/ascredentialproviderextensioncapabilities)). Apple describes the key as allowing the provider "to show up in one-time-code text fields, to allowing filling time-based verification codes".
- **The flow, step by step:**
  1. The provider or its host app saves identities into the shared `ASCredentialIdentityStore`. The host app may update the store too ([Apple](https://developer.apple.com/documentation/authenticationservices/ascredentialidentitystore)).
  2. The identities show up as AutoFill suggestions.
  3. "After the person selects a credential identity", the system calls `provideCredentialWithoutUserInteraction(for:)` with an `ASOneTimeCodeCredentialRequest`.
  4. The extension answers with `completeOneTimeCodeRequest`. If it needs UI, it cancels with `userInteractionRequired` and the system calls `prepareInterfaceToProvideCredential(for:)` ([Apple](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller/providecredentialwithoutuserinteraction(for:)-3mo23)).
  5. A person can also "tap a button to see a list of all available OTPs", which calls `prepareOneTimeCodeCredentialList(for:)` ([Apple](https://developer.apple.com/documentation/authenticationservices/providing-one-time-passcodes-to-autofill)).
- **Site matching.** `prepareOneTimeCodeCredentialList(for:)` receives the page's service identifiers, most specific first (`[m.example.com, example.com]`). The array "might be empty, but your extension still shows credentials" ([Apple](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller/prepareonetimecodecredentiallist(for:))). Identifier types are `domain`, `URL` and `app` ([Apple](https://developer.apple.com/documentation/authenticationservices/ascredentialserviceidentifier/identifiertype)).
- **Entitlement.** Both the extension and its containing app need `com.apple.developer.authentication-services.autofill-credential-provider` ([Apple: ASCredentialProviderViewController](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller)). It covers AutoFill "in Safari and other apps" ([Apple](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.authentication-services.autofill-credential-provider)). "AutoFill credential provider" is available to Developer ID apps ([Apple: Supported capabilities (macOS)](https://developer.apple.com/help/account/reference/supported-capabilities-macos)).
- **User enablement.** The person turns the provider on under System Settings › General › AutoFill & Passwords ([Apple Support 120758](https://support.apple.com/en-us/120758)). The containing app can call `ASSettingsHelper.requestToTurnOnCredentialProviderExtension`, which shows a prompt, or open the settings pane ([Apple](https://developer.apple.com/documentation/authenticationservices/assettingshelper)). WWDC24 says people "can now select up to three apps to use with AutoFill" ([WWDC24 session 10125](https://developer.apple.com/videos/play/wwdc2024/10125/)).
- **No "insert any text" on macOS.** `ProvidesTextToInsert` and `prepareInterfaceForUserChoosingTextToInsert()` would fill any field, but they exist on iOS/iPadOS 18 only ([Apple](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller/prepareinterfaceforuserchoosingtexttoinsert())).
- **Tauri support.** Tauri's macOS bundler has no app-extension target. `bundle.macOS.files` copies arbitrary files into `<App>.app/Contents`, and Tauri's own example uses it to place `embedded.provisionprofile` ([Tauri: macOS Application Bundle](https://v2.tauri.app/distribute/macos-application-bundle/)). The bundler source shows:
  - Custom files are copied but not added to the list of paths it signs.
  - It signs every target with the single `bundle.macOS.entitlements` file.
  - It calls `codesign --force` per target, without `--deep`.

  ([`tauri-bundler/src/bundle/macos/app.rs`](https://github.com/tauri-apps/tauri/blob/7b568e9c025598fc30c063c675a832c4a31e075c/crates/tauri-bundler/src/bundle/macos/app.rs), [`sign.rs`](https://github.com/tauri-apps/tauri/blob/7b568e9c025598fc30c063c675a832c4a31e075c/crates/tauri-bundler/src/bundle/macos/sign.rs), [`tauri-macos-sign/src/keychain.rs`](https://github.com/tauri-apps/tauri/blob/7b568e9c025598fc30c063c675a832c4a31e075c/crates/tauri-macos-sign/src/keychain.rs))
- **Sandbox.** Xcode's templates for macOS app extensions include App Sandbox by default ([Apple, App Extension Programming Guide (archived)](https://developer.apple.com/library/archive/documentation/General/Conceptual/ExtensibilityPG/ExtensionCreation.html)).

### Inference

- **It works on a pull basis.** Sendbox can't push a code into the page. It can only appear when the person opens AutoFill on an OTP field.
  - Sendbox could save an `ASOneTimeCodeCredentialIdentity` from the host app at Capture time ("Sendbox – latest code"). The suggestion would then already be listed when the field gets focus, and the extension would fetch the newest code when it's picked.
  - That is two clicks, never zero. This is still the only macOS-native way to "react to a waiting field".
- **Which service identifier to save is the hard part.** An Email doesn't say which site it is for. The candidates are:
  - a user setting such as `localhost` or `myapp.test`;
  - the `OTP-Token` origin (see Cross-cutting);
  - relying on the list UI, which receives the page's identifiers anyway.
- **It is meant for TOTP, but the API doesn't enforce that.** Apple frames the feature around TOTP. `ASOneTimeCodeCredential(code:)` takes any string, so an emailed code fits the API.
- **Chrome and Firefox are probably not covered.** Apple's own route to third-party browsers is a browser extension. No source says Chrome or Firefox call third-party credential providers for OTP fields.
- **The Tauri build would look like this:**
  1. Build the `.appex` in a separate Xcode target (Swift).
  2. Sign it first with its own entitlements (sandbox, AutoFill, `com.apple.security.network.client` to reach `127.0.0.1`) and its own provisioning profile.
  3. Copy it to `Contents/PlugIns/` through `bundle.macOS.files`.
  4. Let Tauri sign the outer app, adding the AutoFill entitlement and `embedded.provisionprofile` to the app.

  Today Tauri imports the certificate into its own throwaway keychain ([docs/releasing.md](../releasing.md)), so the release workflow would need a separate signing step before `tauri build`. Both the app and the extension then need Developer ID provisioning profiles, which Sendbox doesn't use today.

### Unverified

- Whether Safari passes `localhost`, `127.0.0.1` or a `.test` domain as a service identifier, and whether identities saved for `localhost` match `http://localhost:3000`.
- Whether macOS loads an extension whose containing app is not sandboxed. Sendbox isn't.
- Whether Chrome, Edge or Firefox on macOS show third-party OTP providers.

## 3. Local IMAP server that Mail.app subscribes to

### Documented

- **Mail is a documented source.** Codes received in Mail autofill in Safari from macOS Sonoma on ([Apple Newsroom](https://www.apple.com/newsroom/2023/06/macos-sonoma-brings-new-capabilities-for-elevating-productivity-and-creativity/)).
- **Setting up Mail is how a Mac starts receiving emailed codes.** On macOS 27.3 (beta), `presentAccountsToSetUp` shows "system UI that shows the user email accounts they may wish to set up in Mail to receive one-time codes" ([Apple](https://developer.apple.com/documentation/authenticationservices/asdeliveredverificationcodesmanager/presentaccountstosetup(_:reason:anchor:)-7e3ja)).
- **Consuming a code changes the Email in Mail.** `consumeOneTimeCode` "will mark a code's containing message as read in the Messages and Mail apps. Depending on the user's preference, this may also delete the code's containing message" ([Apple](https://developer.apple.com/documentation/authenticationservices/asdeliveredverificationcodesmanager/consumeonetimecode(_:))).
- **Apple documents no conditions.** When developers asked which Emails qualify, an Apple Frameworks Engineer only asked for `.eml` samples through Feedback ([Apple Developer Forums 738690](https://developer.apple.com/forums/thread/738690)).
- **An account can be pre-filled with a configuration profile.** The Mail payload (`com.apple.mail.managed`) can be installed by hand on macOS, and has `IncomingMailServerHostName`, `IncomingMailServerPortNumber` and `IncomingMailServerUseSSL` ([Apple Device Management: Mail](https://developer.apple.com/documentation/devicemanagement/mail)).

### Inference

- **Cost.** Sendbox would need an IMAP server in `sendbox-core` ([IMAP4rev2, RFC 9051](https://www.rfc-editor.org/rfc/rfc9051.html)) that serves the Inbox. It would also need a way to add the account: a generated `.mobileconfig` with SSL off and the loopback host.
- **Side effects.** Mail becomes a second client of the Inbox. Mail's read state and "delete after use" would then arrive as IMAP flag and expunge commands, which may change Unread state or delete Emails in Sendbox.
- **Upside.** It needs no extension, no entitlement and no bundle change. On macOS 27, credential providers that call `ASDeliveredVerificationCodesManager`, such as other password managers, could also see Sendbox codes.

### Unverified

- Whether Mail has to be running for Safari to offer the code.
- Whether a plain IMAP account on `127.0.0.1` without TLS qualifies.
- How long a code is offered.
- Whether codes are offered on `http://localhost` pages, and how the sender's domain must relate to the page's domain. Forum users report subdomain mismatches breaking it ([forum 738690](https://developer.apple.com/forums/thread/738690)).
- Whether browsers other than Safari get the code on macOS 26/27.

## 4. Windows

### Documented

- **The only credential plugin is for passkeys.** Windows 11 24H2 added "plugin passkey managers" through the WebAuthn Plugin APIs (`WebAuthNPluginAddAuthenticator`…). They cover "management operations for passkeys (FIDO2 credentials)" ([Microsoft Learn: WebAuthn APIs](https://learn.microsoft.com/en-us/windows/security/identity-protection/hello-for-business/webauthn-apis)). One-time codes and passwords aren't mentioned.
- **Toasts may show a "copy code" button.** Windows 11 Insider builds added "a copy button for quickly copying two-factor authentication (2FA) codes in notification toasts from apps installed on the PC or from phones linked to the PC", detected on a "best effort" basis ([Windows Insider Blog, build 25295](https://blogs.windows.com/windows-insider/2023/02/09/announcing-windows-11-insider-preview-build-25295/); [build 22624.1470](https://blogs.windows.com/windows-insider/2023/03/23/announcing-windows-11-insider-preview-build-22621-1470-and-22624-1470/)).
- **Tauri notifications need an installed app.** On Windows they "only work for installed apps" ([Tauri: Notification plugin](https://v2.tauri.app/plugin/notification/)). Sendbox's NSIS install counts.

### Inference

- **There is no OS-level OTP AutoFill a third-party app can feed on Windows.** Edge has no documented feature for this: the only results are user Q&A ([Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/2373709/your-phone-app-to-autofill-one-time-passwords-%28otp))).
- **A Sendbox toast that contains the code may get the copy button for free.** Details are under Unverified.

### Unverified

- Whether the toast copy button reached general Windows 11 releases, and in which locales.
- Whether it fires for an unpackaged NSIS-installed app such as Sendbox.

## 5. Browser extensions

### 5a. Chromium (Chrome, Edge) and Firefox

#### Documented

- **Spotting the waiting field.** Content scripts run in the page, so they can watch focus on `input[autocomplete~="one-time-code"]`. A `http://localhost/*` match pattern "matches any localhost port", and `http://127.0.0.1/*` covers the IP ([Chrome: Match patterns](https://developer.chrome.com/docs/extensions/develop/concepts/match-patterns)).
- **Option 1: loopback HTTP.** The extension service worker can fetch cross-origin hosts it has `host_permissions` for. Content scripts "are also subject to the same origin policy" ([Chrome: Cross-origin network requests](https://developer.chrome.com/docs/extensions/develop/concepts/network-requests)). For Chrome's Local Network Access restrictions (Chrome 142+), the Chrome team says: "We do not currently have plans to apply LNA restrictions to extensions… extensions that have the necessary host permissions are allowed to make local network requests" ([Chrome: Adapting your website for LNA, updated May 2026](https://docs.google.com/document/d/1QQkqehw8umtAgz5z0um7THx-aoU251p705FbIQjDuGs/edit)).
- **Option 2: native messaging.** The browser starts a host binary declared in a JSON manifest and talks to it over stdio. `connectNative` keeps it running, while `sendNativeMessage` spawns one process per message. The calls are "not available inside content scripts" ([Chrome: Native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging)). Manifest locations:

  | Browser | macOS | Windows |
  | --- | --- | --- |
  | Chrome | `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/` | `HKCU\Software\Google\Chrome\NativeMessagingHosts\…` |
  | Edge | `~/Library/Application Support/Microsoft Edge/NativeMessagingHosts/` | `HKCU\Software\Microsoft\Edge\NativeMessagingHosts\…`, falling back to the Chromium and Chrome keys |
  | Firefox | `~/Library/Application Support/Mozilla/NativeMessagingHosts/` | `HKCU\Software\Mozilla\NativeMessagingHosts\…` |

  ([Edge: Native messaging](https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging); [MDN: Native manifests](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_manifests))
- **Distribution:**
  - **Chrome Web Store:** a one-time registration fee ([Chrome](https://developer.chrome.com/docs/webstore/register)). On Windows and macOS, externally installed extensions must point their update URL at the Chrome Web Store ([Chrome: Alternative installation methods](https://developer.chrome.com/docs/extensions/how-to/distribute/install-extensions)).
  - **Edge Add-ons:** "no registration fee" ([Microsoft Learn](https://learn.microsoft.com/en-us/microsoft-edge/extensions/publish/create-dev-account)).
  - **Firefox:** extensions "need to be signed by Mozilla" for release Firefox. Unlisted self-distribution is allowed but still signed and may be reviewed ([Extension Workshop](https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/)). From Firefox 127, MV3 host permissions are granted at install ([Extension Workshop: MV3 migration](https://extensionworkshop.com/documentation/develop/manifest-v3-migration-guide/)).

#### Inference

- **This is the only mechanism that knows a page is waiting, on every OS and in every major browser.** When the field gets focus, the extension can:
  - offer the newest code captured after the page loaded;
  - or long-poll for the next one, the way `wait_for_email` already waits for the next Capture.
- **Loopback HTTP is simpler than native messaging.** Sendbox already serves HTTP on `127.0.0.1`. Native messaging adds a host binary and per-browser registration, and would only proxy to the running app anyway.
  - The catch is the port, which is configurable in Settings.
  - The MCP endpoint today only accepts `Origin`s `http://localhost:*`, `http://127.0.0.1:*` and `http://[::1]:*` (`crates/sendbox-core/src/mcp.rs`). An extension request carries `chrome-extension://…` or `moz-extension://…`, so it needs a dedicated endpoint or an allowlist change. That also touches the README's security section.
- **The Tauri bundle doesn't change.** The extension ships separately.

#### Unverified

- Whether filling works with framework-controlled inputs (React, Vue) and split multi-box OTP inputs, and which heuristics are needed when `autocomplete="one-time-code"` is missing.

### 5b. Safari Web Extension

#### Documented

- **It ships inside an app.** A Safari web extension is an app extension shipped inside a macOS app. It can be distributed "outside the Mac App Store" when signed with Developer ID and notarized ([Apple: Distributing your Safari web extension](https://developer.apple.com/documentation/safariservices/distributing-your-safari-web-extension)). The Xcode project comes from `xcrun safari-web-extension-packager` ([Apple](https://developer.apple.com/documentation/safariservices/packaging-a-web-extension-for-safari)). The App Store Connect packager targets TestFlight and the App Store ([Apple](https://developer.apple.com/documentation/safariservices/packaging-and-distributing-safari-web-extensions-with-app-store-connect)).
- **Messaging with the app:**
  - The background script calls `browser.runtime.sendNativeMessage` and reaches only the containing app's native extension. Content scripts cannot.
  - The macOS app can push to the JavaScript with `SFSafariApplication.dispatchMessage` after the script opens `connectNative`.
  - The app, the native extension and the JavaScript each run "in their own sandboxed environments".

  ([Apple: Messaging between the app and JavaScript](https://developer.apple.com/documentation/safariservices/messaging-between-the-app-and-javascript-in-a-safari-web-extension))
- **User setup.** The person turns the extension on and grants site access "for a single use, for the day, or for all websites" ([Apple: Managing permissions](https://developer.apple.com/documentation/safariservices/managing-safari-web-extension-permissions)). Unsigned extensions only run with "Allow unsigned extensions", and temporary ones are removed after 24 hours ([Apple: Running your Safari web extension](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension)).

#### Inference

- **Reuse.** The same JavaScript as 5a would work, packaged by Xcode.
- **Bundling cost.** It is identical to section 2: a sandboxed `.appex` signed outside Tauri's bundler and copied into `Contents/PlugIns`.
- **Push from Sendbox.** It would mean calling `SFSafariApplication` from Rust through Objective-C bindings.

#### Unverified

- Whether the extension's background script can fetch `http://127.0.0.1:<port>` directly, which would avoid native messaging.

## 6. WebOTP API

### Documented

- `navigator.credentials.get({ otp: { transport: ["sms"] } })`. The only transport value is `"sms"` ([WICG WebOTP](https://wicg.github.io/web-otp/); [MDN](https://developer.mozilla.org/en-US/docs/Web/API/WebOTP_API)).
- It works in Chrome 84+ on Android. On desktop, Chrome only receives SMS from an Android phone signed into "the same Google account". "Safari doesn't support the WebOTP JavaScript API" ([Chrome: WebOTP](https://developer.chrome.com/docs/identity/web-apis/web-otp)).

### Inference

Not relevant to Sendbox. The browser fulfils the request from its own SMS pipeline, and no third-party app can feed it. An extension could in theory shim `navigator.credentials.get` in the page's main world, but that only helps apps that call WebOTP, and the content-script approach in 5a already covers those pages.

## 7. Fallback: copy to clipboard and notify

- **Plugins.** Tauri has clipboard and notification plugins ([clipboard](https://v2.tauri.app/plugin/clipboard/), [notification](https://v2.tauri.app/plugin/notification/)). Notification action buttons are mobile only, so a desktop notification can't carry a "Copy" button through the plugin ([Tauri](https://v2.tauri.app/plugin/notification/)).
- **Windows.** The OS may add its own copy button to a toast that contains a code (section 4). To keep codes out of clipboard history and cloud sync, write the `ExcludeClipboardContentFromMonitorProcessing` format, or the `CanIncludeInClipboardHistory` and `CanUploadToCloudClipboard` formats ([Microsoft Learn: Clipboard formats](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats)).
- **macOS.** `NSPasteboard.ContentsOptions.currentHostOnly` keeps the code off other devices' Universal Clipboard ([Apple](https://developer.apple.com/documentation/appkit/nspasteboard/contentsoptions/currenthostonly)).
- **No idea whether a field is waiting.** This option pushes the latest code and nothing more.

## Cross-cutting

### Knowing that a page is waiting

| Mechanism | Can it tell a page is waiting? |
| --- | --- |
| Browser extensions (5a, 5b) | Yes, through focus events on the one-time-code field. |
| Apple's own pipeline (sections 1 and 3) | Yes, for the system. It pushes a code that arrives while the field is focused. Sendbox only reaches it through Mail. |
| Credential provider (section 2) | Only when the person opens AutoFill on the field. |
| WebOTP | The page announces it is waiting, but only the browser's SMS pipeline can answer. |
| Clipboard and notification | No. |

### Finding the code in an Email

Sections 2, 5 and 7 need Sendbox to extract the code itself. In section 3, Apple's detector does it.

- **Heuristics.** Apple's heuristic looks for words like "code" or "passcode" next to the code ([WWDC18 204](https://developer.apple.com/videos/play/wwdc2018/204/)).
- **The domain-bound last line.** Apple and WICG define `@domain #code` ([Apple](https://developer.apple.com/documentation/security/enabling-autofill-for-domain-bound-sms-codes)).
- **The `OTP-Token` header.** An individual IETF draft from Google defines `OTP-Token: "123456"; origin="https://example.com"` ([draft-goto-otp-token-01, Sept 2026](https://datatracker.ietf.org/doc/draft-goto-otp-token/)). The origin must be "a potentially trustworthy origin", which includes `http://localhost` and `127.0.0.0/8` ([W3C Secure Contexts §3.1](https://w3c.github.io/webappsec-secure-contexts/#is-origin-trustworthy)). The draft has no formal standing, and no implementation is named.

Inference: if a developer's app adds `OTP-Token`, Sendbox learns both the code and the exact origin the code is for, `http://localhost:3000` included. That would resolve the service-identifier problem in section 2 and let the extension in 5a refuse to fill a code on the wrong origin.

## Open questions for a spike

1. **Mail intake on localhost.**
   - Setup: a throwaway IMAP server on `127.0.0.1:1143` without TLS, added to Mail through a `.mobileconfig`. Deliver an Email "Your verification code is 482913" with and without a final `@localhost #482913` line. Open an `http://localhost:3000` page with `<input autocomplete="one-time-code">` in Safari on macOS 26 and 27.
   - Record: is the code offered? Is it still offered with Mail quit? After 3 and 10 minutes? When From is `noreply@example.com`? In Chrome?
2. **Notification as a source.**
   - Setup: post a macOS user notification from a signed test app, with the text "Your verification code is 482913".
   - Record: does Safari offer it on a one-time-code field (macOS 27)? Repeat on Windows 11 25H2 with a toast from an NSIS-installed unpackaged app and check for the "Copy" button.
3. **Credential provider and localhost.**
   - Setup: a minimal Xcode macOS app with an OTP credential provider extension. Save an `ASOneTimeCodeCredentialIdentity` for the `domain` identifier `localhost`, and another for `myapp.test`.
   - Record: which pages show the suggestion (`http://localhost:3000`, `http://127.0.0.1:3000`, `https://myapp.test`)? What `serviceIdentifiers` reach `prepareOneTimeCodeCredentialList`? Do Chrome or Firefox ever show the provider?
4. **An `.appex` inside a Tauri bundle.**
   - Setup: pre-sign the extension from experiment 3 with its own entitlements and profile. Copy it to `Contents/PlugIns/` with `bundle.macOS.files`, add `embedded.provisionprofile` and the AutoFill entitlement to the app, and run the signed and notarized release build.
   - Record: does `codesign --verify --deep --strict` pass? Does notarization pass? Is the extension listed by `pluginkit -m -v` and offered in System Settings › General › AutoFill & Passwords, with Sendbox itself unsandboxed?
5. **Safari Web Extension reaching Sendbox.**
   - Setup: from a Safari web extension background script with `host_permissions: ["http://127.0.0.1/*"]`, `fetch("http://127.0.0.1:1026/…")`.
   - Record: does it succeed, or is native messaging (`sendNativeMessage` to a sandboxed handler with `network.client`) required?
6. **Chromium and Firefox extension end to end.**
   - Setup: in current Chrome, Edge and Firefox on macOS and Windows, fetch Sendbox from the service worker or background script. Fill a React-controlled input and a six-box split OTP input on `http://localhost:5173` and on an `https://*.test` dev domain.
   - Record: does the fill fire the framework's change handlers? Does any LNA prompt appear?
7. **Field coverage.**
   - Setup: survey the OTP screens of common auth libraries and starter kits for `autocomplete="one-time-code"`.
   - Record: how often the attribute is present. That shows how much the extension must rely on heuristics.
