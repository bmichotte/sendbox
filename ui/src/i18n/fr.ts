// Every string the windows show, in French, key for key as in en.ts: `tsc` fails on a missing or
// extra key. It uses the French terms of GLOSSARY.md, and the French typography: a no-break space
// (\u00a0) before ":", "?" and "!", inside « », and between a number and its unit.

import type { en } from "./en";
import { fileSize, plural } from "./format";
import { code, type RichText } from "./rich";

export const fr = {
  email: {
    noSender: "(sans expéditeur)",
    noSubject: "(sans objet)",
  },
  inbox: {
    title: "Boîte de réception",
    smtpOn: (address: string): RichText => ["SMTP sur ", code(address)],
    smtpPortInUse: (port: number) =>
      `Port SMTP ${port} déjà utilisé\u00a0: choisissez-en un autre dans les Réglages`,
    clearAll: "Tout effacer…",
    senders: "Expéditeurs",
    all: "Tous",
    unreadCount: (count: number) =>
      plural("fr", count, { one: `${count} non lu`, other: `${count} non lus` }),
    unreadPrefix: "Non lu\u00a0: ",
    searchLabel: "Rechercher par expéditeur, destinataire ou objet",
    searchPlaceholder: "Rechercher un expéditeur, un destinataire ou un objet",
    notCapturing: "Capture impossible",
    noMatchTitle: "Aucun e-mail correspondant",
    noMatch: "Aucun e-mail de cet onglet ne correspond à la recherche.",
    emptyTitle: "Aucun e-mail pour l'instant",
    empty: (address: string): RichText => [
      "Dirigez le transport SMTP de votre application vers ",
      code(address),
      ", sans TLS. Expéditeurs, destinataires, identifiants\u00a0: tout est accepté, et rien n'est jamais distribué.",
    ],
    to: (addresses: string) => `À\u00a0: ${addresses}`,
    delete: "Supprimer",
    deleteLabel: (subject: string | null) =>
      subject === null ? "Supprimer cet e-mail" : `Supprimer «\u00a0${subject}\u00a0»`,
  },
  detail: {
    back: "← Boîte de réception",
    tabs: { html: "HTML", text: "Texte", headers: "En-têtes", raw: "Source" },
    from: "De\u00a0:",
    to: "À\u00a0:",
    cc: "Cc\u00a0:",
    noHtml: "Cet e-mail n'a pas de version HTML.",
    htmlFrameTitle: "Version HTML",
    noText: "Cet e-mail n'a pas de version texte.",
    smtpEnvelope: "Enveloppe SMTP",
    envelopeSender: "Expéditeur de l'enveloppe",
    nullSender: "<> (expéditeur nul)",
    envelopeRecipients: "Destinataires de l'enveloppe",
    headers: "En-têtes",
    attachments: (count: number) =>
      plural("fr", count, { one: "Pièce jointe", other: "Pièces jointes" }),
    noName: "(sans nom)",
    save: "Enregistrer…",
    size: (bytes: number) => fileSize("fr", bytes, ["o", "Ko", "Mo", "Go"]),
  },
  settings: {
    apply: "Appliquer",
    portInUse: (port: number) =>
      `Le port ${port} est déjà utilisé. Choisissez-en un autre, ou cliquez de nouveau sur Appliquer une fois qu'il est libéré.`,
    language: {
      label: "Langue",
      system: "Système",
      description:
        "Système\u00a0: la langue de macOS ou de Windows si Sendbox est disponible dans cette langue, sinon l'anglais.",
    },
    smtpPort: {
      label: "Port SMTP",
      description: (host: string): RichText => [
        "Les applications envoient leurs e-mails à ",
        code(host),
        " sur ce port, sans TLS.",
      ],
    },
    mcpPort: {
      label: "Port MCP",
      description: (url: string): RichText => ["Les agents se connectent à ", code(url), "."],
    },
    retentionLimit: {
      label: "Limite de conservation",
      unit: (count: number) => plural("fr", count, { one: "e-mail", other: "e-mails" }),
      description:
        "La boîte de réception garde au plus ce nombre d'e-mails\u00a0: au-delà, les plus anciens sont supprimés, lus ou non. Si vous l'abaissez, les e-mails en trop sont supprimés aussitôt.",
    },
    mcpMarksRead: {
      label: "Marquer comme lus les e-mails lus via MCP",
      description: "Un e-mail qu'un agent lit via MCP n'est plus marqué non lu.",
    },
    notifyCodes: {
      label: "Notifier quand un e-mail contient un code",
      description:
        "Une notification système affiche le code (un code de vérification, par exemple) avec l'expéditeur et l'objet de l'e-mail. Cliquer dessus quand elle s'affiche ouvre l'e-mail. Les e-mails sans code ne donnent lieu à aucune notification.",
    },
    copyCodes: {
      label: "Copier les codes dans le presse-papiers",
      description:
        "Chaque code est placé dans le presse-papiers, prêt à être collé, à la place de ce que vous aviez copié. Au bout de 90\u00a0secondes, ou quand Sendbox se ferme, il en est retiré\u00a0: le texte que vous aviez copié revient, ou le presse-papiers est vidé s'il contenait autre chose ou un mot de passe. Si vous avez copié autre chose entre-temps, ce contenu est conservé.",
    },
    checkForUpdates: {
      label: "Rechercher les mises à jour automatiquement",
      description:
        "Au lancement puis toutes les 24\u00a0heures, Sendbox demande à GitHub si une version plus récente est sortie et la propose dans le menu de son icône. Rien n'est téléchargé ni installé tant que vous ne choisissez pas de mettre à jour. «\u00a0Rechercher les mises à jour…\u00a0» dans ce menu fonctionne dans tous les cas.",
    },
    launchAtLogin: {
      label: "Ouvrir à la connexion",
      description: "Lancer Sendbox à l'ouverture de votre session.",
      needsApproval:
        "macOS attend que vous autorisiez Sendbox dans Réglages Système › Général › Ouverture.",
    },
  },
} satisfies typeof en;
