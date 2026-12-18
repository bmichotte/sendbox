// Every string the windows show, in English: the source every other language follows (fr.ts).
// Strings with values are functions; the shell's own strings are in
// crates/sendbox-app/src/strings.rs.

import { fileSize, plural } from "./format";
import { code, type RichText } from "./rich";

export const en = {
  email: {
    noSender: "(no sender)",
    noSubject: "(no subject)",
  },
  inbox: {
    title: "Inbox",
    smtpOn: (address: string): RichText => ["SMTP on ", code(address)],
    smtpPortInUse: (port: number) => `SMTP port ${port} in use: choose another in Settings`,
    clearAll: "Clear all…",
    senders: "Senders",
    all: "All",
    /** For screen readers, next to a tab's Unread count. */
    unreadCount: (count: number) => `${count} unread`,
    /** For screen readers, before the sender of an Unread Email. */
    unreadPrefix: "Unread: ",
    searchLabel: "Search by sender, recipient or subject",
    searchPlaceholder: "Search sender, recipient or subject",
    notCapturing: "Not Capturing",
    noMatchTitle: "No matching Emails",
    noMatch: "No Email in this tab matches the search.",
    emptyTitle: "No Emails yet",
    empty: (address: string): RichText => [
      "Point your app's SMTP transport at ",
      code(address),
      ", without TLS. Any sender, recipient and credentials are accepted, and nothing is ever delivered.",
    ],
    to: (addresses: string) => `To: ${addresses}`,
    delete: "Delete",
    deleteLabel: (subject: string | null) =>
      subject === null ? "Delete this Email" : `Delete ${subject}`,
  },
  detail: {
    back: "← Inbox",
    tabs: { html: "HTML", text: "Text", headers: "Headers", raw: "Raw" },
    from: "From:",
    to: "To:",
    cc: "Cc:",
    noHtml: "This Email has no HTML version.",
    htmlFrameTitle: "HTML version",
    noText: "This Email has no text version.",
    smtpEnvelope: "SMTP envelope",
    envelopeSender: "Envelope sender",
    nullSender: "<> (null sender)",
    envelopeRecipients: "Envelope recipients",
    headers: "Headers",
    attachments: (count: number) =>
      plural("en", count, { one: "Attachment", other: "Attachments" }),
    noName: "(no name)",
    save: "Save…",
    size: (bytes: number) => fileSize("en", bytes, ["B", "KB", "MB", "GB"]),
  },
  settings: {
    apply: "Apply",
    portInUse: (port: number) =>
      `Port ${port} is in use. Choose another port, or Apply again once it is free.`,
    language: {
      label: "Language",
      system: "System",
      description: "System: the language of macOS or Windows if Sendbox speaks it, English otherwise.",
    },
    smtpPort: {
      label: "SMTP port",
      description: (host: string): RichText => [
        "Apps send their Emails to ",
        code(host),
        " on this port, without TLS.",
      ],
    },
    mcpPort: {
      label: "MCP port",
      description: (url: string): RichText => ["Agents connect to ", code(url), "."],
    },
    retentionLimit: {
      label: "Retention limit",
      unit: (count: number) => plural("en", count, { one: "Email", other: "Emails" }),
      description:
        "The Inbox keeps at most this many Emails: beyond it, the oldest are deleted, read or not. Lowering it deletes them right away.",
    },
    mcpMarksRead: {
      label: "MCP reads mark Emails as read",
      description: "An Email an agent reads over MCP is no longer Unread.",
    },
    notifyCodes: {
      label: "Notify when an Email has a Code",
      description:
        "A system notification shows the Code (a verification code, say) with the Email's sender and subject. Clicking it when it appears opens the Email. Emails without a Code don't notify.",
    },
    copyCodes: {
      label: "Copy Codes to the clipboard",
      description:
        "Each Code goes on the clipboard, ready to paste, in place of what you had copied. After 90 seconds, or when Sendbox quits, it comes off: the text you had copied comes back, or the clipboard is emptied if it held something else or a password. If you copied something since, it stays.",
    },
    checkForUpdates: {
      label: "Check for updates automatically",
      description:
        "At launch and every 24 hours, Sendbox asks GitHub whether a newer version is out and offers it in the tray menu. Nothing is downloaded or installed until you choose to update. Check for updates… in the tray menu works either way.",
    },
    launchAtLogin: {
      label: "Launch at login",
      description: "Start Sendbox when you log in.",
      needsApproval:
        "macOS waits for you to allow Sendbox in System Settings › General › Login Items.",
    },
  },
};

/** The strings of one language. */
export type Strings = typeof en;
