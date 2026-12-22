"use strict";
/// Suggestions of new parts and removal requests (the `#submit` and `#remove=<number>`
/// views): signed-in users propose, an administrator approves them in the
/// administration. On a server of the shared parts a new part states the licence or source of its data; the server
/// checks the part when it is sent and again when it is approved. Loaded after edit.js (PART_FIELDS, PART_HINTS,
/// partInput, facetValues) and before portal.js, whose helpers it uses.

async function submissionForm() {
  setNav();
  document.getElementById("facets").innerHTML = "";
  if (!session) {
    content('<div class="status">' + esc(t("Sign in to suggest a part or a removal")) + "</div>");
    return;
  }
  let catalogs = [];
  try { catalogs = await api("/catalogs"); } catch (e) {}
  const values = await facetValues();
  const part = { top_group: "Electrical", lifecycle: "Active", currency: "EUR", price_unit: 1, quantity_unit: "pcs" };
  let html = '<form id="sf" class="detail"><div class="head"><div><a href="#" id="sf-back">← ' + esc(t("Back to the results")) + "</a><h2>" +
    esc(t("Suggest a new part")) + "</h2></div></div>";
  html += '<div class="form" style="margin-bottom:14px">' + labelFor("Part number", '<input id="sf-number">') + '<div><input id="sf-number" required autocomplete="off"></div></div>';
  html += '<div class="grid">';
  for (const [title, fields] of PART_FIELDS) {
    html += '<div class="box"><h3>' + esc(t(title)) + '</h3><div class="form">';
    for (const [f, label, kind] of fields) {
      const hint = PART_HINTS[f];
      html += labelFor(label, partInput(f, kind, part, catalogs)) + "<div>" + partInput(f, kind, part, catalogs) + (hint ? '<div class="hint">' + esc(hintText(f, hint)) + "</div>" : "") + "</div>";
    }
    html += "</div></div>";
  }
  html += "</div>";
  // Only the shared parts of OpenECraft need a licence.
  const shared = !!(serverInfo && serverInfo.shared_parts);
  html += (shared ? '<label class="check" style="margin:10px 0"><input type="checkbox" id="sf-licence" required> ' + esc(t("I confirm that the data may be passed on under the stated licence")) + "</label>" : "") +
    '<p class="hint muted">' + esc(t("An administrator checks and approves the suggestion before the part is added")) + "</p>" +
    '<div class="buttons sticky"><button class="primary">' + esc(t("Submit")) + '</button><button type="button" id="sf-cancel">' + esc(t("Cancel")) + '</button><span id="sf-msg"></span></div></form>';
  html += '<form id="rf" class="box section" style="margin-top:18px"><h3>' + esc(t("Request removal")) + "</h3>" +
    '<p class="hint muted">' + esc(t("Signed-in users may ask for a part to be removed; an administrator decides")) + '</p><div class="form">';
  html += field("Part number", '<input id="rf-number" required autocomplete="off"' + (submitNumber ? ' value="' + esc(submitNumber) + '"' : "") + ">");
  html += field("Reason", '<textarea id="rf-reason" rows="3" required></textarea>');
  html += '</div><div class="buttons"><button class="primary">' + esc(t("Request removal")) + '</button><span id="rf-msg"></span></div></form>';
  html += datalist("pf-makers", values.manufacturer.concat(Object.values(catalogManufacturers))) + datalist("pf-groups", values.group) + datalist("pf-subgroups", values.subgroup);
  content(html);
  const el = id => document.getElementById(id);
  // The address of this view leads back to it, so Back and Cancel go to the results.
  const back = () => { view = "parts"; go(); };
  el("sf-back").onclick = e => { e.preventDefault(); back(); };
  el("sf-cancel").onclick = back;
  for (const f of ["description", "manufacturer"].concat(shared ? ["licence"] : [])) el("pf-" + f).required = true;
  (submitNumber ? el("rf-reason") : el("sf-number")).focus();
  el("sf").onsubmit = async e => {
    e.preventDefault();
    const number = el("sf-number").value;
    if (!number.trim() || number.trim() !== number) { message("sf-msg", t("A part number must not be empty or start or end with blanks")); return; }
    if (shared && !el("sf-licence").checked) { message("sf-msg", t("I confirm that the data may be passed on under the stated licence")); return; }
    const next = Object.assign({}, part, { number });
    for (const [, fields] of PART_FIELDS) {
      for (const [f, , kind] of fields) {
        const v = el("pf-" + f).value;
        next[f] = kind === "number" ? (parseFloat(String(v).replace(",", ".")) || 0) : kind === "int" ? Math.max(1, parseInt(v, 10) || 1) : v.trim();
      }
    }
    const button = e.target.querySelector("button.primary");
    button.disabled = true;
    try {
      await api("/submissions", { method: "POST", json: { kind: "NewPart", part: next, number, licence_confirmed: shared } });
      message("sf-msg", t("The suggestion was sent; an administrator will check it"), true);
      el("sf-number").value = "";
      if (shared) el("sf-licence").checked = false;
    } catch (err) {
      message("sf-msg", err.status === 409 ? tp("Part {} exists already", number) : err.message);
    }
    button.disabled = false;
  };
  el("rf").onsubmit = async e => {
    e.preventDefault();
    const number = el("rf-number").value.trim();
    const reason = el("rf-reason").value.trim();
    if (!number) { message("rf-msg", t("A part number must not be empty or start or end with blanks")); return; }
    const button = e.target.querySelector("button.primary");
    button.disabled = true;
    try {
      await api("/submissions", { method: "POST", json: { kind: "Removal", number, reason } });
      message("rf-msg", t("The removal request was sent; an administrator will decide"), true);
      el("rf-reason").value = "";
    } catch (err) {
      message("rf-msg", err.message);
    }
    button.disabled = false;
  };
}
