# Sendbox

A local email-capture tool for developers: apps send email to it over SMTP, and it keeps them for inspection by a human (the window) and by agents (the MCP) instead of delivering them.

## Language

Each term gives its _French_ form, the one the French strings of the windows and the shell use.

**Capture**:
Accepting an email over SMTP and keeping it in the Inbox instead of delivering it. Nothing captured ever leaves the machine.
_Avoid_: delivery, relay, send
_French_: capture, capturer

**Email**:
A message captured by Sendbox, kept in the Inbox until it is deleted or pruned by the Retention limit.
_Avoid_: message, mail
_French_: e-mail (pl. e-mails)

**Code**:
A one-time code (verification code, OTP) that Sendbox finds in an Email, for the person or the agent to type where the app asks for it.
_Avoid_: OTP, token, PIN
_French_: code

**Inbox**:
The single collection of all captured Emails. There is exactly one; there are no projects or separate mailboxes.
_Avoid_: mailbox, project
_French_: boîte de réception

**Sender tab**:
A view of the Inbox showing only the Emails from one sender: the From address (ignoring display name and case), or, for an Email without one, its envelope sender. Emails with neither are in the "(no sender)" tab. One exists per sender present in the Inbox, alongside an "All" view of the whole Inbox.
_Avoid_: folder, project, category
_French_: onglet d'expéditeur; "All" is "Tous", "(no sender)" is "(sans expéditeur)"

**Unread**:
The state of an Email nobody has read yet: neither the user in the window nor, by default, an agent through the MCP.
_Avoid_: new
_French_: non lu

**Retention limit**:
The maximum number of Emails the Inbox keeps. When it is exceeded, the oldest Emails are pruned. Configurable by the user.
_Avoid_: quota, max size
_French_: limite de conservation
