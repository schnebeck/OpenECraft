//! Data of `crate::integration` that the project file holds (see `docs/architecture.md`).


use super::Page;
use openecraft_i18n::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Integration {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    /// Links of the parts, by part number.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub items: BTreeMap<String, ItemLink>,
    /// Links of the pages, by page id: they stay with a page that is renamed or moved
    /// to another structure or document kind.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub page_links: BTreeMap<u64, DocLink>,
    /// Links of the pages by page name, as files before 0.1.5 keep them. Such a link is
    /// the link of the one page with that name until an import changes it, which moves
    /// it to `page_links` ([`Integration::page_link_mut`]); the integration check
    /// reports the others ([`Integration::unplaced_links`]).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub documents: BTreeMap<String, DocLink>,
    #[serde(skip_serializing_if = "DocLink::is_default")]
    pub project: DocLink,
    /// Values at the last export, per connector: `target|key|field` → value.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub baseline: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<SyncEntry>,
    /// How files of other systems are read into the open project (roadmap 3.22), by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub import_schemes: Vec<ImportScheme>,
    /// Exports with their settings for one target (roadmap 3.22), by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub export_profiles: Vec<ExportProfile>,
}

/// An export with its settings for one target: the exporter, the language of the texts,
/// the values of its parameters and the characters the target accepts in names (4.16;
/// none: those the exporter declares). The host passes the characters to the exporter
/// as the parameter `charset`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportProfile {
    pub name: String,
    /// The name of the exporter (`list_exports`).
    pub exporter: String,
    /// A language of the project; empty: the source language.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// The values of parameters of the exporter as text, by parameter name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charset: Option<openecraft_base::charset::Charset>,
}

/// How the records of a file of another system become devices of the project: which
/// column holds the device tag and which the ID of the other system, which column fills
/// which field, each with a conversion, and what happens to a device of that system the
/// file no longer names. An empty value never clears a filled one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ImportScheme {
    pub name: String,
    /// The system the IDs of the file belong to; empty: the one the import is given.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub system: String,
    /// The column of the device tag (the key of a record).
    pub key: ColumnMap,
    /// The column of the ID of the other system; no column: the file has none.
    #[serde(skip_serializing_if = "ColumnMap::is_empty")]
    pub id: ColumnMap,
    /// The fields of the device filled from columns.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldMap>,
    pub missing: Missing,
}

/// A column of the file and the conversion of its values: an expression of the format language
/// over `value` (`openecraft_base::import_conversion`). The steps of older versions
/// (`trim|prefix:-`) are read as the expression that gives the same values.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnMap {
    pub column: String,
    #[serde(skip_serializing_if = "String::is_empty", deserialize_with = "conversion")]
    pub convert: String,
}

/// A conversion as it is read: steps of older versions become the expression.
fn conversion<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s = String::deserialize(d)?;
    Ok(openecraft_base::import_conversion::upgrade(&s).unwrap_or(s))
}

impl ColumnMap {
    pub fn is_empty(&self) -> bool {
        self.column.trim().is_empty()
    }
}

/// A field of the device and the column that fills it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldMap {
    pub field: String,
    #[serde(flatten)]
    pub from: ColumnMap,
}

/// What an import does with a device that has an ID of the system and that the file no
/// longer names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    /// Nothing: it is not listed.
    #[default]
    Leave,
    /// It is listed in the proposal, nothing changes.
    Mark,
    /// It is proposed for deletion (a row to tick), unless it is used beside the device list.
    Delete,
}

/// Why a link an older file keeps by page name belongs to no page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unplaced {
    /// No page has the name.
    NoPage,
    /// Several pages have the name (pages of different structures).
    SeveralPages,
    /// The one page with the name has a link by its id.
    Replaced,
}

impl Integration {
    /// The link of every page, in their order: by page id, otherwise the link an older
    /// file keeps by the page name if no other page has that name.
    pub fn links_of_pages<'a>(&'a self, pages: &[Page]) -> Vec<Option<&'a DocLink>> {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        if !self.documents.is_empty() {
            for p in pages {
                *count.entry(p.name.as_str()).or_default() += 1;
            }
        }
        pages
            .iter()
            .map(|p| self.page_links.get(&p.id).or_else(|| if count.get(p.name.as_str()) == Some(&1) { self.documents.get(&p.name) } else { None }))
            .collect()
    }

    /// The link of one page of `pages` (see [`Integration::links_of_pages`]).
    pub fn page_link<'a>(&'a self, page: &Page, pages: &[Page]) -> Option<&'a DocLink> {
        self.page_links.get(&page.id).or_else(|| {
            let old = self.documents.get(&page.name)?;
            (pages.iter().filter(|p| p.name == page.name).count() == 1).then_some(old)
        })
    }

    /// The link of a page to change: a link an older file keeps by its name moves to
    /// the page id first.
    pub fn page_link_mut(&mut self, page: &Page, pages: &[Page]) -> &mut DocLink {
        if !self.page_links.contains_key(&page.id) && self.page_link(page, pages).is_some() {
            if let Some(old) = self.documents.remove(&page.name) {
                self.page_links.insert(page.id, old);
            }
        }
        self.page_links.entry(page.id).or_default()
    }

    /// Links older files keep by page name that belong to no page, and why.
    pub fn unplaced_links<'a>(&'a self, pages: &[Page]) -> Vec<(&'a str, &'a DocLink, Unplaced)> {
        self.documents
            .iter()
            .filter_map(|(name, link)| {
                let mut named = pages.iter().filter(|p| &p.name == name);
                let why = match (named.next(), named.next()) {
                    (None, _) => Unplaced::NoPage,
                    (Some(_), Some(_)) => Unplaced::SeveralPages,
                    (Some(p), None) if self.page_links.contains_key(&p.id) => Unplaced::Replaced,
                    _ => return None,
                };
                Some((name.as_str(), link, why))
            })
            .collect()
    }

    /// Moves the links of pages that were generated again to the new pages:
    /// `(old id, new id)`.
    pub fn carry_page_links(&mut self, moves: impl IntoIterator<Item = (u64, u64)>) {
        for (old, new) in moves {
            if let Some(link) = self.page_links.remove(&old) {
                self.page_links.insert(new, link);
            }
        }
    }

    /// Drops the links of pages the project does not have any more.
    pub fn drop_deleted_pages(&mut self, pages: &[Page]) {
        if !self.page_links.is_empty() {
            let ids: std::collections::BTreeSet<u64> = pages.iter().map(|p| p.id).collect();
            self.page_links.retain(|id, _| ids.contains(id));
        }
    }
}

/// One exchange with another system.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncEntry {
    pub date: String,
    pub connector: String,
    pub direction: Direction,
    /// Exported records or applied changes.
    pub count: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub conflicts: usize,
}

pub(crate) fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    #[default]
    Export,
    Import,
}

/// Data of a part in the other systems.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemLink {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub erp_number: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub revision: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub lifecycle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead_time: Option<u32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub order_status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ordered: Option<f32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub delivery: String,
}

/// Settings of a connection to one system: the connector and the column names the
/// other system uses for the neutral fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub connector: String,
    /// Field code → column name of the other system.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub mapping: BTreeMap<String, String>,
}

/// Neutral field of the exchange. The code is the column / key name in exported
/// files; imports also accept the aliases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    PartNumber,
    ErpNumber,
    ItemId,
    Revision,
    Lifecycle,
    Description,
    Manufacturer,
    TypeNumber,
    OrderNumber,
    Supplier,
    Quantity,
    Unit,
    Price,
    Currency,
    Stock,
    LeadTime,
    ToOrder,
    Total,
    OrderStatus,
    Ordered,
    Delivery,
    Tag,
    /// Devices that use a part (lists, not a key).
    Devices,
    Enclosure,
    Face,
    X,
    Y,
    Z,
    Width,
    Height,
    Depth,
    Net,
    From,
    To,
    WireNumber,
    Color,
    CrossSection,
    Length,
    StripFrom,
    StripTo,
    FerruleFrom,
    FerruleTo,
    /// The other wire (its far end) crimped into the twin ferrule of the `from` end.
    TwinFrom,
    TwinTo,
    Cable,
    Core,
    Job,
    Status,
    Note,
    Document,
    DocumentNumber,
    State,
    /// The GUID of the object in exchange files (`Project::guid`), by which an import
    /// finds it again after a rename.
    Guid,
}

/// Number, revision and state of a document (the project or a page) in the PDM system.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocLink {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub revision: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
}

impl Field {
    pub const ALL: [Field; 53] = [
        Field::PartNumber,
        Field::ErpNumber,
        Field::ItemId,
        Field::Revision,
        Field::Lifecycle,
        Field::Description,
        Field::Manufacturer,
        Field::TypeNumber,
        Field::OrderNumber,
        Field::Supplier,
        Field::Quantity,
        Field::Unit,
        Field::Price,
        Field::Currency,
        Field::Stock,
        Field::LeadTime,
        Field::ToOrder,
        Field::Total,
        Field::OrderStatus,
        Field::Ordered,
        Field::Delivery,
        Field::Tag,
        Field::Devices,
        Field::Enclosure,
        Field::Face,
        Field::X,
        Field::Y,
        Field::Z,
        Field::Width,
        Field::Height,
        Field::Depth,
        Field::Net,
        Field::From,
        Field::To,
        Field::WireNumber,
        Field::Color,
        Field::CrossSection,
        Field::Length,
        Field::StripFrom,
        Field::StripTo,
        Field::FerruleFrom,
        Field::FerruleTo,
        Field::TwinFrom,
        Field::TwinTo,
        Field::Cable,
        Field::Core,
        Field::Job,
        Field::Status,
        Field::Note,
        Field::Document,
        Field::DocumentNumber,
        Field::State,
        Field::Guid,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Field::PartNumber => "part_number",
            Field::ErpNumber => "erp_number",
            Field::ItemId => "item_id",
            Field::Revision => "revision",
            Field::Lifecycle => "lifecycle",
            Field::Description => "description",
            Field::Manufacturer => "manufacturer",
            Field::TypeNumber => "type_number",
            Field::OrderNumber => "order_number",
            Field::Supplier => "supplier",
            Field::Quantity => "quantity",
            Field::Unit => "unit",
            Field::Price => "price",
            Field::Currency => "currency",
            Field::Stock => "stock",
            Field::LeadTime => "lead_time_days",
            Field::ToOrder => "to_order",
            Field::Total => "total",
            Field::OrderStatus => "order_status",
            Field::Ordered => "ordered",
            Field::Delivery => "delivery",
            Field::Tag => "tag",
            Field::Devices => "devices",
            Field::Enclosure => "enclosure",
            Field::Face => "face",
            Field::X => "x",
            Field::Y => "y",
            Field::Z => "z",
            Field::Width => "width",
            Field::Height => "height",
            Field::Depth => "depth",
            Field::Net => "potential",
            Field::From => "from",
            Field::To => "to",
            Field::WireNumber => "wire_number",
            Field::Color => "color",
            Field::CrossSection => "cross_section",
            Field::Length => "length_mm",
            Field::StripFrom => "strip_from_mm",
            Field::StripTo => "strip_to_mm",
            Field::FerruleFrom => "ferrule_from",
            Field::FerruleTo => "ferrule_to",
            Field::TwinFrom => "twin_from",
            Field::TwinTo => "twin_to",
            Field::Cable => "cable",
            Field::Core => "core",
            Field::Job => "job",
            Field::Status => "status",
            Field::Note => "note",
            Field::Document => "document",
            Field::DocumentNumber => "document_number",
            Field::State => "state",
            Field::Guid => "guid",
        }
    }

    pub fn from_code(code: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.code() == code.trim())
    }

    pub fn title(self) -> &'static str {
        match self {
            Field::PartNumber => tr("Part number"),
            Field::ErpNumber => tr("ERP number"),
            Field::ItemId => tr("Item ID"),
            Field::Revision => tr("Revision"),
            Field::Lifecycle => tr("Lifecycle state"),
            Field::Description => tr("Description"),
            Field::Manufacturer => tr("Manufacturer"),
            Field::TypeNumber => tr("Type number"),
            Field::OrderNumber => tr("Order number"),
            Field::Supplier => tr("Supplier"),
            Field::Quantity => tr("Quantity"),
            Field::Unit => tr("Unit"),
            Field::Price => tr("Price"),
            Field::Currency => tr("Currency"),
            Field::Stock => tr("Stock"),
            Field::LeadTime => tr("Lead time (days)"),
            Field::ToOrder => tr("To order"),
            Field::Total => tr("Total"),
            Field::OrderStatus => tr("Order status"),
            Field::Ordered => tr("Ordered"),
            Field::Delivery => tr("Delivery date"),
            Field::Tag => tr("Device tag"),
            Field::Devices => tr("Devices"),
            Field::Enclosure => tr("Enclosure"),
            Field::Face => tr("Face"),
            Field::X => "X",
            Field::Y => "Y",
            Field::Z => "Z",
            Field::Width => tr("Width"),
            Field::Height => tr("Height"),
            Field::Depth => tr("Depth"),
            Field::Net => tr("Potential"),
            Field::From => tr("From"),
            Field::To => tr("To"),
            Field::WireNumber => tr("Wire number"),
            Field::Color => tr("Colour"),
            Field::CrossSection => tr("Cross-section"),
            Field::Length => tr("Length (mm)"),
            Field::StripFrom => tr("Stripping from (mm)"),
            Field::StripTo => tr("Stripping to (mm)"),
            Field::FerruleFrom => tr("Ferrule from"),
            Field::FerruleTo => tr("Ferrule to"),
            Field::TwinFrom => tr("Twin ferrule with (from)"),
            Field::TwinTo => tr("Twin ferrule with (to)"),
            Field::Cable => tr("Cable"),
            Field::Core => tr("Core"),
            Field::Job => tr("Job"),
            Field::Status => tr("Status"),
            Field::Note => tr("Note"),
            Field::Document => tr("Document"),
            Field::DocumentNumber => tr("Document number"),
            Field::State => tr("State"),
            Field::Guid => "GUID",
        }
    }

    /// Column names other systems commonly use (compared without case, spaces and
    /// punctuation).
    pub fn aliases(self) -> &'static [&'static str] {
        match self {
            Field::PartNumber => &["part", "partno", "article", "articlenumber", "material", "materialnumber", "artikel", "artikelnummer", "teilenummer", "articlenr", "partnr", "reference"],
            Field::ErpNumber => &["erp", "erpid", "erpitem", "sapnumber", "sapmaterial", "itemnumber", "itemno", "materialnr", "sachnummer"],
            Field::ItemId => &["plmid", "plmitem", "item", "objectid", "partid", "teileid"],
            Field::Revision => &["rev", "version", "index", "revisionindex", "aenderungsindex", "änderungsindex"],
            Field::Lifecycle => &["lifecyclestate", "lifecyclestatus", "releasestatus", "freigabestatus", "lebenszyklus", "maturity"],
            Field::Description => &["text", "designation", "name", "bezeichnung", "beschreibung", "materialdescription"],
            Field::Manufacturer => &["vendor", "maker", "hersteller", "mfr"],
            Field::TypeNumber => &["type", "typenumber", "typ", "typnummer", "mpn"],
            Field::OrderNumber => &["ordernumber", "orderno", "bestellnummer", "ordercode"],
            Field::Supplier => &["lieferant", "distributor", "creditor", "kreditor"],
            Field::Quantity => &["qty", "count", "amount", "menge", "anzahl", "required"],
            Field::Unit => &["uom", "unitofmeasure", "einheit", "mengeneinheit", "quantityunit"],
            Field::Price => &["unitprice", "netprice", "preis", "einzelpreis", "nettopreis", "cost"],
            Field::Currency => &["curr", "waehrung", "währung"],
            Field::Stock => &["onhand", "inventory", "available", "bestand", "lagerbestand", "stockquantity"],
            Field::LeadTime => &["leadtime", "deliverytime", "lieferzeit", "wiederbeschaffungszeit", "leadtimedays"],
            Field::ToOrder => &["orderquantity", "bestellmenge"],
            Field::Total => &["totalprice", "gesamtpreis", "sum"],
            Field::OrderStatus => &["orderstate", "bestellstatus", "postatus", "purchaseorderstatus"],
            Field::Ordered => &["orderedquantity", "confirmedquantity", "bestellt", "bestaetigtemenge"],
            Field::Delivery => &["deliverydate", "confirmeddate", "eta", "liefertermin", "lieferdatum"],
            Field::Tag => &["device", "devicetag", "bmk", "betriebsmittelkennzeichen", "refdes", "reference designator", "designator", "component", "refs"],
            Field::Devices => &["usedby", "devicetags"],
            Field::Enclosure => &["location", "cabinet", "schrank", "ort", "einbauort"],
            Field::Face => &["side", "seite", "mountingface"],
            Field::X => &["posx", "xmm", "positionx"],
            Field::Y => &["posy", "ymm", "positiony"],
            Field::Z => &["posz", "zmm", "positionz"],
            Field::Width => &["w", "breite"],
            Field::Height => &["h", "hoehe", "höhe"],
            Field::Depth => &["d", "tiefe"],
            Field::Net => &["net", "netname", "signal", "potenzial"],
            Field::From => &["source", "von", "start", "endpointa", "sidea", "terminala"],
            Field::To => &["target", "destination", "nach", "ziel", "end", "endpointb", "sideb", "terminalb"],
            Field::WireNumber => &["wire", "wireno", "wireid", "drahtnummer", "aderkennzeichnung", "verbindungsnummer"],
            Field::Color => &["colour", "farbe", "wirecolor"],
            Field::CrossSection => &["crosssection", "csa", "querschnitt", "mm2", "gauge"],
            Field::Length => &["length", "laenge", "länge", "cutlength"],
            Field::StripFrom => &["stripa", "stripfrom", "abisolierlaengea"],
            Field::StripTo => &["stripb", "stripto", "abisolierlaengeb"],
            Field::FerruleFrom => &["ferrulea", "aderendhuelsea"],
            Field::FerruleTo => &["ferruleb", "aderendhuelseb"],
            Field::TwinFrom => &["twina", "doublecrimpa", "zwillingaderendhuelsea"],
            Field::TwinTo => &["twinb", "doublecrimpb", "zwillingaderendhuelseb"],
            Field::Cable => &["cabletag", "kabel"],
            Field::Core => &["coreno", "ader"],
            Field::Job => &["jobno", "order", "auftrag", "position"],
            Field::Status => &["result", "state", "ergebnis", "processingstatus"],
            Field::Note => &["comment", "message", "remark", "bemerkung", "error", "fehler"],
            Field::Document => &["page", "sheet", "blatt", "documentname"],
            Field::DocumentNumber => &["docno", "documentno", "dokumentnummer", "drawingnumber", "zeichnungsnummer"],
            Field::State => &["documentstate", "status", "dokumentstatus", "workflowstate"],
            Field::Guid => &["uuid", "globalid", "objectguid"],
        }
    }
}

impl DocLink {
    pub fn is_default(&self) -> bool {
        *self == DocLink::default()
    }
}

impl Integration {
    pub fn is_empty(&self) -> bool {
        *self == Integration::default()
    }

    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.name == name)
    }
}

#[cfg(test)]
mod tests;
