/* Local-only console. User content and command output are always text nodes. */
"use strict";
const words = {
  de: {
    "Operations":"Betrieb","Language":"Sprache","Infrastructure operations":"Infrastruktur verwalten","SSH profiles":"SSH-Profile","Containers":"Container","Tasks":"Aufgaben","History":"Verlauf","Settings":"Einstellungen","Refresh":"Aktualisieren","Name":"Name","Host":"Host","SSH user":"SSH-Benutzer","Port":"Port","Business":"Geschäftsbereich","Private key path (optional)":"Pfad zum privaten Schlüssel (optional)","Container runtime":"Container-Laufzeit","Save profile":"Profil speichern","SSH profile":"SSH-Profil","Discover containers":"Container ermitteln","Timeout (seconds)":"Zeitlimit (Sekunden)","Execution policy":"Ausführungsrichtlinie","Use default":"Standard verwenden","Require approval":"Freigabe erforderlich","Automatic":"Automatisch","Start at (local time, optional)":"Start (Ortszeit, optional)","Repeat interval (seconds; 0 disables)":"Wiederholung (Sekunden; 0 deaktiviert)","Dependencies":"Abhängigkeiten","Command":"Befehl","Save task":"Aufgabe speichern","Activity":"Aktivitäten","Default execution policy":"Standardrichtlinie","History retention (days)":"Aufbewahrung (Tage)","Failure webhook (HTTPS, optional)":"Fehler-Webhook (HTTPS, optional)","Save settings":"Einstellungen speichern","Open terminal":"Terminal öffnen","Open shell":"Shell öffnen","View logs":"Protokolle anzeigen","Associate business":"Geschäftsbereich zuordnen","Queue workflow":"Ablauf einreihen","Approve":"Freigeben","Cancel":"Abbrechen","Pause schedule":"Zeitplan pausieren","Saved":"Gespeichert","Queued":"Eingereiht","Done":"Erledigt","Working…":"Wird verarbeitet…","No records yet":"Noch keine Einträge","Review command":"Befehl prüfen","Run this workflow?":"Diesen Ablauf ausführen?","Open interactive shell?":"Interaktive Shell öffnen?","Choose a business label":"Geschäftsbereich eingeben","Open this console from ITGLA to authenticate.":"Öffnen Sie diese Konsole über ITGLA, um sich anzumelden.",
    "Local operator console. Jobs continue while the desktop is closed; this computer must remain running. Unattended jobs require SSH keys or an agent and a previously verified host key.":"Lokale Betriebskonsole. Aufgaben laufen nach dem Schließen der Desktop-App weiter; dieser Computer muss eingeschaltet bleiben. Unbeaufsichtigte Aufgaben benötigen SSH-Schlüssel oder einen Agenten und einen zuvor geprüften Hostschlüssel.",
    "Passwords are entered only in the native SSH terminal. Keys and SSH config stay on this computer.":"Passwörter werden nur im nativen SSH-Terminal eingegeben. Schlüssel und SSH-Konfiguration bleiben auf diesem Computer.",
    "Discovery and logs are read-only. Opening a shell permits changes with the SSH user's permissions.":"Ermittlung und Protokollanzeige sind schreibgeschützt. Eine Shell erlaubt Änderungen mit den Rechten des SSH-Benutzers.",
    "Commands run on the selected remote Linux host using sh with stop-on-error. Dependencies must all succeed. Do not put passwords or tokens in scripts; output may contain sensitive information.":"Befehle laufen auf dem ausgewählten Linux-Host über sh mit Abbruch bei Fehlern. Alle Abhängigkeiten müssen erfolgreich sein. Keine Passwörter oder Tokens in Skripten speichern; Ausgaben können vertrauliche Informationen enthalten.",
    "Cancelling or timing out SSH does not prove the remote command stopped. Inspect the server before retrying an uncertain operation. Rollback is an explicit task, never automatic.":"SSH-Abbruch oder Zeitüberschreitung beweisen nicht, dass der entfernte Befehl beendet ist. Prüfen Sie den Server vor einem erneuten Versuch. Ein Rollback ist eine ausdrückliche Aufgabe und erfolgt nie automatisch.",
    "Every non-success outcome is recorded. A configured webhook receives job ID and status, never command output. Delivery retries five times; failed deliveries remain visible in Activity.":"Jedes nicht erfolgreiche Ergebnis wird erfasst. Ein konfigurierter Webhook erhält Aufgaben-ID und Status, keine Befehlsausgabe. Die Zustellung wird fünfmal versucht; Fehler bleiben unter Aktivitäten sichtbar.",
    "awaiting_approval":"Freigabe ausstehend","queued":"Eingereiht","running":"Wird ausgeführt","succeeded":"Erfolgreich","failed":"Fehlgeschlagen","cancelled":"Abgebrochen","timed_out":"Zeitüberschreitung","interrupted":"Unterbrochen","blocked":"Blockiert"
  },
  fr: {
    "Operations":"Exploitation","Language":"Langue","Infrastructure operations":"Gérer votre infrastructure","SSH profiles":"Profils SSH","Containers":"Conteneurs","Tasks":"Tâches","History":"Historique","Settings":"Paramètres","Refresh":"Actualiser","Name":"Nom","Host":"Hôte","SSH user":"Utilisateur SSH","Port":"Port","Business":"Activité","Private key path (optional)":"Chemin de la clé privée (facultatif)","Container runtime":"Moteur de conteneurs","Save profile":"Enregistrer le profil","SSH profile":"Profil SSH","Discover containers":"Découvrir les conteneurs","Timeout (seconds)":"Délai maximal (secondes)","Execution policy":"Politique d’exécution","Use default":"Utiliser la valeur par défaut","Require approval":"Approbation requise","Automatic":"Automatique","Start at (local time, optional)":"Début (heure locale, facultatif)","Repeat interval (seconds; 0 disables)":"Intervalle (secondes ; 0 désactive)","Dependencies":"Dépendances","Command":"Commande","Save task":"Enregistrer la tâche","Activity":"Activité","Default execution policy":"Politique d’exécution par défaut","History retention (days)":"Conservation (jours)","Failure webhook (HTTPS, optional)":"Webhook d’échec (HTTPS, facultatif)","Save settings":"Enregistrer les paramètres","Open terminal":"Ouvrir le terminal","Open shell":"Ouvrir un shell","View logs":"Afficher les journaux","Associate business":"Associer une activité","Queue workflow":"Planifier le workflow","Approve":"Approuver","Cancel":"Annuler","Pause schedule":"Suspendre la planification","Saved":"Enregistré","Queued":"En attente","Done":"Terminé","Working…":"Traitement…","No records yet":"Aucun enregistrement","Review command":"Vérifier la commande","Run this workflow?":"Exécuter ce workflow ?","Open interactive shell?":"Ouvrir un shell interactif ?","Choose a business label":"Saisir une activité","Open this console from ITGLA to authenticate.":"Ouvrez cette console depuis ITGLA pour vous authentifier.",
    "Local operator console. Jobs continue while the desktop is closed; this computer must remain running. Unattended jobs require SSH keys or an agent and a previously verified host key.":"Console locale. Les tâches continuent après la fermeture de l’application ; cet ordinateur doit rester allumé. Les tâches sans surveillance nécessitent une clé SSH ou un agent et une clé d’hôte préalablement vérifiée.",
    "Passwords are entered only in the native SSH terminal. Keys and SSH config stay on this computer.":"Les mots de passe sont saisis uniquement dans le terminal SSH natif. Les clés et la configuration SSH restent sur cet ordinateur.",
    "Discovery and logs are read-only. Opening a shell permits changes with the SSH user's permissions.":"La découverte et les journaux sont en lecture seule. Un shell permet des modifications avec les droits de l’utilisateur SSH.",
    "Commands run on the selected remote Linux host using sh with stop-on-error. Dependencies must all succeed. Do not put passwords or tokens in scripts; output may contain sensitive information.":"Les commandes s’exécutent sur l’hôte Linux sélectionné avec sh et arrêt sur erreur. Toutes les dépendances doivent réussir. Ne placez aucun mot de passe ou jeton dans les scripts ; les sorties peuvent être sensibles.",
    "Cancelling or timing out SSH does not prove the remote command stopped. Inspect the server before retrying an uncertain operation. Rollback is an explicit task, never automatic.":"L’annulation ou l’expiration du délai SSH ne prouve pas l’arrêt de la commande distante. Vérifiez le serveur avant de réessayer. Le retour arrière est une tâche explicite, jamais automatique.",
    "Every non-success outcome is recorded. A configured webhook receives job ID and status, never command output. Delivery retries five times; failed deliveries remain visible in Activity.":"Tout résultat non réussi est enregistré. Le webhook reçoit l’identifiant et le statut, jamais la sortie de commande. Cinq tentatives de livraison sont prévues ; les échecs restent visibles dans Activité.",
    "awaiting_approval":"Approbation requise","queued":"En attente","running":"En cours","succeeded":"Réussie","failed":"Échouée","cancelled":"Annulée","timed_out":"Délai dépassé","interrupted":"Interrompue","blocked":"Bloquée"
  }
};
const params = new URLSearchParams(location.hash.slice(1));
Object.assign(words.de, {"Terminal sessions":"Terminal-Sitzungen","Close terminal":"Terminal schließen","closed":"Geschlossen","detached":"Abgekoppelt"});
Object.assign(words.fr, {"Terminal sessions":"Sessions de terminal","Close terminal":"Fermer le terminal","closed":"Fermée","detached":"Détachée"});
Object.assign(words.de, {"Workspace access":"Arbeitsbereich-Zugriff","Members receive revocable API tokens for this workspace. Only administrators approve commands or change settings. Keep tokens private.":"Mitglieder erhalten widerrufbare API-Tokens für diesen Arbeitsbereich. Nur Administratoren geben Befehle frei oder ändern Einstellungen. Tokens vertraulich behandeln.","Role":"Rolle","Viewer":"Leser","Operator":"Bediener","Administrator":"Administrator","Create access token":"Zugriffstoken erstellen","License":"Lizenz","Gumroad product ID":"Gumroad-Produkt-ID","License key":"Lizenzschlüssel","Verify license":"Lizenz prüfen","Revoke":"Widerrufen","Commercial offers are not configured. No payment is enabled.":"Kommerzielle Angebote sind nicht konfiguriert. Zahlungen sind nicht aktiviert.","Commercial offers configured":"Kommerzielle Angebote konfiguriert","License verified":"Lizenz geprüft","Your role does not permit this operation":"Ihre Rolle erlaubt diesen Vorgang nicht","Token shown once. Save it securely.":"Token wird nur einmal angezeigt. Sicher aufbewahren."});
Object.assign(words.fr, {"Workspace access":"Accès à l’espace de travail","Members receive revocable API tokens for this workspace. Only administrators approve commands or change settings. Keep tokens private.":"Les membres reçoivent des jetons API révocables pour cet espace. Seuls les administrateurs approuvent les commandes ou modifient les paramètres. Gardez les jetons confidentiels.","Role":"Rôle","Viewer":"Lecteur","Operator":"Opérateur","Administrator":"Administrateur","Create access token":"Créer un jeton d’accès","License":"Licence","Gumroad product ID":"Identifiant du produit Gumroad","License key":"Clé de licence","Verify license":"Vérifier la licence","Revoke":"Révoquer","Commercial offers are not configured. No payment is enabled.":"Les offres commerciales ne sont pas configurées. Aucun paiement n’est activé.","Commercial offers configured":"Offres commerciales configurées","License verified":"Licence vérifiée","Your role does not permit this operation":"Votre rôle ne permet pas cette opération","Token shown once. Save it securely.":"Jeton affiché une seule fois. Conservez-le en sécurité."});
words.de["Operation rejected. Verify input, SSH access and runtime permissions. No automatic retry was performed."] = "Vorgang abgelehnt. Prüfen Sie Eingaben, SSH-Zugang und Laufzeitberechtigungen. Es wurde kein automatischer Wiederholungsversuch durchgeführt.";
words.fr["Operation rejected. Verify input, SSH access and runtime permissions. No automatic retry was performed."] = "Opération refusée. Vérifiez la saisie, l’accès SSH et les autorisations du moteur. Aucun nouvel essai automatique n’a été effectué.";
words.de["Open the console from ITGLA to authenticate"] = "Öffnen Sie die Konsole über ITGLA, um sich anzumelden";
words.fr["Open the console from ITGLA to authenticate"] = "Ouvrez la console depuis ITGLA pour vous authentifier";
const readPreference = (area, key) => { try { return window[area].getItem(key); } catch { return null; } };
const savePreference = (area, key, value) => { try { window[area].setItem(key, value); } catch { /* Explicit URL choice still works. */ } };
let token = params.get("token") || readPreference("sessionStorage", "itgla.ops.token") || "";
if (token) savePreference("sessionStorage", "itgla.ops.token", token);
history.replaceState(null, "", location.pathname + location.search);
let language = new URLSearchParams(location.search).get("lang") || readPreference("localStorage", "itgla.ops.language") || (navigator.language || "en").split("-")[0];
if (!["en", "de", "fr"].includes(language)) language = "en";
let state;
const $ = id => document.getElementById(id);
const t = key => words[language]?.[key] || key;
function node(tag, text, parent, className) { const el = document.createElement(tag); if (text !== undefined) el.textContent = text; if (className) el.className = className; if (parent) parent.append(el); return el; }
function status(message, error = false) { $("status").textContent = t(message); $("status").className = error ? "error" : ""; }
function localize() { document.documentElement.lang = language; document.title = "ITGLA · " + t("Operations"); document.querySelectorAll("[data-i18n]").forEach(el => { el.textContent = t(el.dataset.i18n); }); $("language").value = language; if (state) render(); }
async function api(path, data) {
  const response = await fetch("/api/" + path, { method: data ? "POST" : "GET", headers: { Authorization: "Bearer " + token, "Content-Type": "application/json" }, body: data ? JSON.stringify(data) : undefined });
  const result = await response.json(); if (!response.ok) throw new Error(result.error || "Operation failed"); return result;
}
async function act(fn, message = "Done") { status("Working…"); try { await fn(); status(message); } catch (error) { status(error.message, true); } }
function button(parent, label, action) { const el = node("button", t(label), parent); el.type = "button"; el.addEventListener("click", () => act(async () => { el.disabled = true; try { await action(); } finally { el.disabled = false; } })); return el; }
function choices(select, list, label) { const selected = [...select.selectedOptions].map(o => o.value); select.replaceChildren(); for (const item of list) { const option = node("option", label(item), select); option.value = item.id; option.selected = selected.includes(item.id); } }
async function refresh() { state = await api("state"); render(); }
function render() {
  const openDetails = new Set([...document.querySelectorAll("details[open][data-key]")].map(el => el.dataset.key));
  const admin = !state.actor || state.actor.role === "admin";
  const viewer = state.actor?.role === "viewer";
  $("identity").textContent = state.actor ? `${state.actor.name} · ${t(({ admin: "Administrator", operator: "Operator", viewer: "Viewer" })[state.actor.role])}` : "";
  $("members").hidden = !admin;
  $("license").hidden = !admin;
  $("settings").hidden = !admin;
  $("profile-form").hidden = !admin;
  $("task-form").hidden = viewer;
  choices($("container-profile"), state.profiles, x => x.name);
  choices($("task-profile"), state.profiles, x => x.name);
  choices($("dependencies"), state.tasks, x => x.name);
  const profileList = $("profile-list"); profileList.replaceChildren();
  for (const item of state.profiles) {
    const row = node("div", undefined, profileList, "row"); node("strong", item.name, row); node("span", `${item.user}@${item.host}:${item.port} · ${item.business}`, row);
    if (!viewer) button(row, "Open terminal", () => api("connect", { profile: item.id }));
  }
  const taskList = $("task-list"); taskList.replaceChildren();
  for (const item of state.tasks) {
    const row = node("div", undefined, taskList, "row"); node("strong", item.name, row);
    node("span", `${item.id} · ${t(item.policy === "default" ? "Use default" : item.policy === "confirm" ? "Require approval" : "Automatic")}${item.next_run ? " · " + new Date(item.next_run * 1000).toLocaleString(language) : ""}`, row);
    const detail = node("details", undefined, row); detail.dataset.key = "task-" + item.id; node("summary", t("Review command"), detail); node("pre", item.command, detail);
    if (!viewer) button(row, "Queue workflow", async () => { if (confirm(t("Run this workflow?") + "\n" + item.name + "\n" + item.command)) { await api("run", { task: item.id }); await refresh(); } });
    if (item.next_run && !viewer) button(row, "Pause schedule", async () => { await api("tasks/pause", { task: item.id }); await refresh(); });
  }
  const jobList = $("job-list"); jobList.replaceChildren();
  for (const job of state.jobs) {
    const row = node("div", undefined, jobList, "row"); node("strong", job.name, row); node("span", t(job.status), row, "badge");
    node("span", ` · ${job.host} · ${new Date(job.created * 1000).toLocaleString(language)} · ${job.id}`, row);
    if (job.command) { const detail = node("details", undefined, row); detail.dataset.key = "command-" + job.id; node("summary", t("Review command"), detail); node("pre", job.command, detail); }
    if (job.output) { const output = node("details", undefined, row); output.dataset.key = "output-" + job.id; node("summary", t("View logs"), output); node("pre", job.output, output); }
    if (job.status === "awaiting_approval" && admin) button(row, "Approve", async () => { if (confirm(t("Review command") + "\n" + job.host + "\n" + job.command)) { await api("jobs/action", { job: job.id, action: "approve" }); await refresh(); } });
    if (["awaiting_approval", "queued", "running"].includes(job.status) && !viewer) button(row, "Cancel", async () => { await api("jobs/action", { job: job.id, action: "cancel" }); await refresh(); });
  }
  for (const list of [profileList, taskList, jobList]) if (!list.children.length) node("p", t("No records yet"), list);
  $("activity").textContent = state.events.map(e => `${new Date(e.at * 1000).toLocaleString(language)} | ${e.actor || "local"} | ${e.action} | ${e.subject}`).join("\n");
  const memberList = $("member-list"); memberList.replaceChildren();
  for (const member of state.members || []) { const row = node("div", `${member.name} · ${t(({admin:"Administrator",operator:"Operator",viewer:"Viewer"})[member.role])}`, memberList, "row"); if (!member.revoked) button(row, "Revoke", async () => { await api("members/revoke", { id: member.id }); await refresh(); }); }
  const commercial = state.commercial || { enabled: false, offers: [] };
  const receipt = state.settings?.license;
  $("commercial-status").textContent = t(commercial.enabled ? "Commercial offers configured" : "Commercial offers are not configured. No payment is enabled.") + (receipt ? ` · ${receipt.tier} · ${new Date(receipt.verified_at * 1000).toLocaleString(language)}` : "");
  $("license-form").hidden = !commercial.enabled;
  const offers = $("offers"); offers.replaceChildren();
  if (commercial.enabled) for (const offer of commercial.offers) { const link = node("a", offer.tier, offers); link.href = offer.url; link.target = "_blank"; link.rel = "noopener noreferrer"; }
  const sessions = $("session-list"); sessions.replaceChildren();
  for (const session of state.sessions || []) {
    const host = state.profiles.find(profile => profile.id === session.profile);
    const row = node("div", `${host?.name || session.profile} · ${session.container} · ${t(session.status)} · ${new Date(session.created * 1000).toLocaleString(language)}`, sessions, "row");
    if (!viewer && session.status === "running") button(row, "Close terminal", async () => { await api("sessions/close", { session: session.id }); await refresh(); });
  }
  if (!sessions.children.length) node("p", t("No records yet"), sessions);
  for (const detail of document.querySelectorAll("details[data-key]")) if (openDetails.has(detail.dataset.key)) detail.open = true;
}
$("member-form").addEventListener("submit", event => { event.preventDefault(); act(async () => { const data = await api("members", Object.fromEntries(new FormData(event.target))); $("new-token").textContent = t("Token shown once. Save it securely.") + "\n" + data.token; await refresh(); }); });
$("license-form").addEventListener("submit", event => { event.preventDefault(); act(async () => { try { await api("license", Object.fromEntries(new FormData(event.target))); await refresh(); } finally { event.target.elements.namedItem("license_key").value = ""; } }, "License verified"); });
$("language").addEventListener("change", event => { language = event.target.value; savePreference("localStorage", "itgla.ops.language", language); const url = new URL(location.href); url.searchParams.set("lang", language); history.replaceState(null, "", url); localize(); });
$("refresh").addEventListener("click", () => act(refresh));
for (const [formId, route] of [["profile-form", "profiles"], ["task-form", "tasks"], ["settings-form", "settings"]]) {
  $(formId).addEventListener("submit", event => { event.preventDefault(); act(async () => {
    const data = Object.fromEntries(new FormData(event.target));
    if (route === "tasks") { data.depends_on = [...$("dependencies").selectedOptions].map(o => o.value); data.next_run = data.start ? Math.floor(new Date(data.start).getTime() / 1000) : 0; delete data.start; }
    await api(route, data); await refresh(); if (route !== "settings") event.target.reset();
  }, "Saved"); });
}
$("list-containers").addEventListener("click", () => act(async () => {
  const profile = $("container-profile").value;
  const result = await api("containers", { profile });
  const list = $("container-list"); list.replaceChildren(); $("container-output").textContent = "";
  for (const container of result.containers) {
    const id = container.ID || container.Id; const row = node("div", undefined, list, "row");
    node("strong", String(container.Names || id), row); node("span", `${container.Image || ""} · ${container.Status || ""}`, row);
    const associated = state.associations.find(a => a.profile === profile && a.container === id);
    if (associated) node("p", associated.business, row);
    if (state.actor?.role !== "viewer") {
      button(row, "View logs", async () => { const r = await api("logs", { profile, container: id }); $("container-output").textContent = r.output; });
      button(row, "Open shell", () => { if (confirm(t("Open interactive shell?"))) return api("connect", { profile, container: id }); });
      button(row, "Associate business", async () => { const business = prompt(t("Choose a business label"), associated?.business || ""); if (business !== null) { await api("associations", { profile, container: id, business }); await refresh(); } });
    }
  }
  if (!list.children.length) node("p", t("No records yet"), list);
}));
localize();
if (!token) status("Open this console from ITGLA to authenticate.", true);
else act(async () => { await refresh(); for (const [key, value] of Object.entries(state.settings)) { const el = $("settings-form").elements.namedItem(key); if (el) el.value = value; } });
// Refresh completed/running job state without replacing drafts or open log panels.
setInterval(async () => {
  if (!token || !state || document.hidden) return;
  try {
    const updated = await api("state");
    const signature = value => JSON.stringify([value.jobs.map(job => [job.id, job.status]), value.events[0]?.id]);
    if (signature(updated) !== signature(state)) { state = updated; render(); }
  } catch { /* Explicit Refresh reports connection failures without interrupting input. */ }
}, 5000);
