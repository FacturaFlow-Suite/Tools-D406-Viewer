package saft

import (
	"fmt"
	"math"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync/atomic"
	"time"

	"FacturaFlow-Tools/D406-Viewer/internal/nomenclatures"
)

var changeSeq int64

var xsdOrder = map[string][]string{
	"Header": {
		"AuditFileVersion", "AuditFileCountry", "AuditFileRegion", "AuditFileDateCreated",
		"SoftwareCompanyName", "SoftwareID", "SoftwareVersion", "Company", "DefaultCurrencyCode",
		"SelectionCriteria", "HeaderComment", "SegmentIndex", "TotalSegmentsInsequence",
		"TaxAccountingBasis", "TaxEntity",
	},
	"Company":           {"RegistrationNumber", "Name", "Address", "Contact", "BankAccount"},
	"Address":           {"StreetName", "Number", "AdditionalAddressDetail", "City", "Region", "PostalCode", "Country", "AddressType"},
	"Contact":           {"ContactPerson", "Telephone", "Email"},
	"ContactPerson":     {"FirstName", "LastName"},
	"SelectionCriteria": {"SelectionStartDate", "SelectionEndDate"},
	"Account": {
		"AccountID", "AccountDescription", "StandardAccountID", "GroupingCategory", "GroupingCode",
		"AccountType", "AccountCreationDate",
		"OpeningDebitBalance", "OpeningCreditBalance", "ClosingDebitBalance", "ClosingCreditBalance",
	},
	"Customer": {
		"CompanyStructure", "CustomerID", "SelfBillingIndicator", "AccountID",
		"OpeningDebitBalance", "OpeningCreditBalance", "ClosingDebitBalance", "ClosingCreditBalance",
	},
	"Supplier": {
		"CompanyStructure", "SupplierID", "SelfBillingIndicator", "AccountID",
		"OpeningDebitBalance", "OpeningCreditBalance", "ClosingDebitBalance", "ClosingCreditBalance",
	},
	"Product": {
		"ProductCode", "GoodsServicesID", "ProductGroup", "Description", "ProductCommodityCode",
		"ProductNumberCode", "ValuationMethod", "UOMBase", "UOMStandard", "UOMToUOMBaseConversionFactor", "Tax",
	},
	"TaxTableEntry":  {"TaxType", "Description", "TaxCodeDetails"},
	"TaxCodeDetails": {"TaxCode", "EffectiveDate", "ExpirationDate", "Description", "TaxPercentage", "FlatTaxRate", "BaseRate", "Country", "Region"},
	"UOMTableEntry":  {"UnitOfMeasure", "Description"},
	"AnalysisTypeTableEntry": {
		"AnalysisType", "AnalysisTypeDescription", "AnalysisID", "AnalysisIDDescription",
	},
	"MovementTypeTableEntry": {"MovementType", "Description"},
	"PhysicalStockEntry": {
		"WarehouseID", "LocationID", "ProductCode", "StockAccountNo", "ProductType", "ProductStatus",
		"StockAccountCommodityCode", "OwnerID", "UOMPhysicalStock", "UOMToUOMBaseConversionFactor",
		"UnitPrice", "OpeningStockQuantity", "OpeningStockValue", "ClosingStockQuantity", "ClosingStockValue",
		"StockCharacteristics",
	},
	"Owner": {"CompanyStructure", "OwnerID", "AccountID"},
	"Asset": {
		"AssetID", "AccountID", "Description", "AssetSupplier", "PurchaseOrderDate",
		"DateOfAcquisition", "StartUpDate", "Valuations",
	},
	"Transaction": {
		"TransactionID", "Period", "PeriodYear", "TransactionDate", "Description",
		"SystemEntryDate", "GLPostingDate", "CustomerID", "SupplierID", "TransactionLine",
	},
	"TransactionLine": {
		"RecordID", "AccountID", "CustomerID", "SupplierID", "Description",
		"DebitAmount", "CreditAmount", "TaxInformation",
	},
	"TaxInformation": {"TaxType", "TaxCode", "TaxPercentage", "TaxBase", "TaxAmount"},
	"Invoice": {
		"InvoiceNo", "CustomerInfo", "SupplierInfo", "AccountID",
		"InvoiceDate", "InvoiceType", "SelfBillingIndicator", "InvoiceLine",
	},
	"InvoiceLine": {
		"LineNumber", "AccountID", "ProductCode", "Quantity", "UnitPrice", "TaxPointDate",
		"Description", "InvoiceLineAmount", "DebitCreditIndicator", "TaxInformation",
	},
	"Payment":     {"PaymentRefNo", "TransactionDate", "PaymentMethod", "Description", "PaymentLine"},
	"PaymentLine": {"LineNumber", "AccountID", "CustomerID", "SupplierID", "DebitCreditIndicator", "PaymentLineAmount", "TaxInformation"},
	"StockMovement": {
		"MovementReference", "MovementDate", "MovementPostingDate", "MovementPostingTime",
		"TaxPointDate", "MovementType", "SourceID", "SystemID", "DocumentReference", "Line",
	},
	"StockMovementLine": {
		"LineNumber", "AccountID", "TransactionID", "CustomerID", "SupplierID",
		"ShipTo", "ShipFrom", "ProductCode", "StockAccountNo", "Quantity", "UnitOfMeasure",
		"UOMToUOMPhysicalStockConversion", "BookValue", "MovementSubType", "MovementComments", "TaxInformation",
	},
	"AssetTransaction": {
		"AssetTransactionID", "AssetID", "AssetTransactionType", "Description",
		"AssetTransactionDate", "Supplier", "TransactionID", "AssetTransactionValuations",
	},
}

// LoadFile reads and parses a SAF-T D406 XML file from disk.
func LoadFile(path string, noms *nomenclatures.Store) (*Document, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("nu s-a putut citi fișierul: %w", err)
	}
	doc, err := ParseBytes(raw, filepath.Base(path), noms)
	if err != nil {
		return nil, err
	}
	doc.FilePath = path
	return doc, nil
}

// ParseBytes parses a SAF-T D406 XML byte slice.
func ParseBytes(raw []byte, fileName string, noms *nomenclatures.Store) (*Document, error) {
	root, err := ParseXMLTree(raw)
	if err != nil {
		return nil, err
	}
	if root.LocalName != "AuditFile" {
		return nil, fmt.Errorf("XML-ul nu pare să fie un fișier SAF-T (elementul rădăcină este <%s>, nu <AuditFile>)", root.LocalName)
	}

	doc := &Document{
		Root:     root,
		FileName: fileName,
	}

	doc.Header = parseHeader(root)
	doc.MasterFiles = parseMasterFiles(root)
	doc.GeneralLedger = parseGeneralLedger(root, &doc.MasterFiles)

	sd := root.Child("SourceDocuments")
	doc.SourceDocuments = SourceDocuments{
		SalesInvoices:     parseInvoices(sd.Child("SalesInvoices"), "sales", &doc.MasterFiles),
		PurchaseInvoices:  parseInvoices(sd.Child("PurchaseInvoices"), "purchase", &doc.MasterFiles),
		Payments:          parsePayments(sd.Child("Payments"), &doc.MasterFiles),
		MovementOfGoods:   parseMovements(sd.Child("MovementOfGoods")),
		AssetTransactions: parseAssetTransactions(sd.Child("AssetTransactions")),
	}

	doc.Audit = RunAudit(doc, noms)
	return doc, nil
}

// SaveToFile writes the modified XML back to disk atomically.
func (d *Document) SaveToFile(path string) error {
	if d == nil || d.Root == nil {
		return fmt.Errorf("niciun document încărcat")
	}
	if path == "" {
		path = d.FilePath
	}
	if path == "" {
		return fmt.Errorf("calea fișierului de salvare nu este specificată")
	}
	return AtomicWriteFile(path, d.Root.Serialize())
}

// RecordChange records an undoable change in the document changelog.
func (d *Document) RecordChange(section, target, field, oldVal, newVal string, undoFn func()) {
	if oldVal == newVal {
		return
	}
	entry := ChangeEntry{
		ID:       atomic.AddInt64(&changeSeq, 1),
		Time:     time.Now().Format("15:04:05"),
		Section:  section,
		Target:   target,
		Field:    field,
		OldValue: oldVal,
		NewValue: newVal,
		UndoFn:   undoFn,
	}
	d.Changelog = append([]ChangeEntry{entry}, d.Changelog...)
}

func (d *Document) UndoChange(id int64, noms *nomenclatures.Store) bool {
	for i, c := range d.Changelog {
		if c.ID == id {
			if c.UndoFn != nil {
				c.UndoFn()
			}
			d.Changelog = append(d.Changelog[:i], d.Changelog[i+1:]...)
			d.Audit = RunAudit(d, noms)
			return true
		}
	}
	return false
}

func (d *Document) UndoAll(noms *nomenclatures.Store) {
	for _, c := range d.Changelog {
		if c.UndoFn != nil {
			c.UndoFn()
		}
	}
	d.Changelog = nil
	d.Audit = RunAudit(d, noms)
}

func parseAddressString(addr *XMLNode) string {
	if addr == nil {
		return ""
	}
	parts := []string{
		addr.ChildText("StreetName"),
		addr.ChildText("Number"),
		addr.ChildText("AdditionalAddressDetail"),
		addr.ChildText("City"),
		addr.ChildText("Region"),
		addr.ChildText("PostalCode"),
		addr.ChildText("Country"),
	}
	var nonEmpty []string
	for _, p := range parts {
		if p != "" {
			nonEmpty = append(nonEmpty, p)
		}
	}
	return strings.Join(nonEmpty, ", ")
}

type amountVal struct {
	Amount   float64
	Currency string
}

func parseAmountNode(el *XMLNode) amountVal {
	if el == nil {
		return amountVal{}
	}
	return amountVal{
		Amount:   el.ChildFloat("Amount"),
		Currency: el.ChildText("CurrencyCode"),
	}
}

func parseHeader(root *XMLNode) Header {
	h := root.Child("Header")
	if h == nil {
		return Header{Currency: "RON"}
	}
	comp := h.Child("Company")
	addr := comp.Child("Address")
	contact := comp.Child("Contact")
	person := contact.Child("ContactPerson")
	sel := h.Child("SelectionCriteria")
	bankEls := comp.ChildrenNamed("BankAccount")
	var banks []string
	for _, b := range bankEls {
		iban := b.ChildText("IBANNumber")
		if iban == "" {
			iban = b.ChildText("BankAccountNumber")
		}
		if iban != "" {
			banks = append(banks, iban)
		}
	}
	var firstBank *XMLNode
	if len(bankEls) > 0 {
		firstBank = bankEls[0]
	}
	cur := h.ChildText("DefaultCurrencyCode")
	if cur == "" {
		cur = "RON"
	}
	fn := person.ChildText("FirstName")
	ln := person.ChildText("LastName")
	contactName := strings.TrimSpace(fn + " " + ln)
	iban := ""
	if len(banks) > 0 {
		iban = banks[0]
	}

	return Header{
		El:                 h,
		CompEl:             comp,
		AddrEl:             addr,
		ContactEl:          contact,
		PersonEl:           person,
		SelEl:              sel,
		BankEl:             firstBank,
		Version:            h.ChildText("AuditFileVersion"),
		Country:            h.ChildText("AuditFileCountry"),
		Region:             h.ChildText("AuditFileRegion"),
		DateCreated:        h.ChildText("AuditFileDateCreated"),
		SoftwareCompany:    h.ChildText("SoftwareCompanyName"),
		SoftwareID:         h.ChildText("SoftwareID"),
		SoftwareVersion:    h.ChildText("SoftwareVersion"),
		Currency:           cur,
		PeriodStart:        sel.ChildText("SelectionStartDate"),
		PeriodEnd:          sel.ChildText("SelectionEndDate"),
		HeaderComment:      h.ChildText("HeaderComment"),
		SegmentIndex:       h.ChildText("SegmentIndex"),
		TotalSegments:      h.ChildText("TotalSegmentsInsequence"),
		TaxAccountingBasis: h.ChildText("TaxAccountingBasis"),
		TaxEntity:          h.ChildText("TaxEntity"),
		Company: CompanyInfo{
			CUI:         comp.ChildText("RegistrationNumber"),
			Name:        comp.ChildText("Name"),
			Street:      addr.ChildText("StreetName"),
			StreetNo:    addr.ChildText("Number"),
			City:        addr.ChildText("City"),
			Region:      addr.ChildText("Region"),
			PostalCode:  addr.ChildText("PostalCode"),
			Country:     addr.ChildText("Country"),
			Address:     parseAddressString(addr),
			FirstName:   fn,
			LastName:    ln,
			ContactName: contactName,
			Telephone:   contact.ChildText("Telephone"),
			Email:       contact.ChildText("Email"),
			IBAN:        iban,
			IBANs:       banks,
		},
	}
}

func parseMasterFiles(root *XMLNode) MasterFiles {
	mf := MasterFiles{
		AccountMap:  make(map[string]*Account),
		CustomerMap: make(map[string]*Partner),
		SupplierMap: make(map[string]*Partner),
	}
	el := root.Child("MasterFiles")
	mf.El = el
	if el == nil {
		return mf
	}

	// 2.1 GeneralLedgerAccounts
	for _, acc := range el.Child("GeneralLedgerAccounts").ChildrenNamed("Account") {
		od := acc.ChildFloat("OpeningDebitBalance")
		oc := acc.ChildFloat("OpeningCreditBalance")
		cd := acc.ChildFloat("ClosingDebitBalance")
		cc := acc.ChildFloat("ClosingCreditBalance")
		item := &Account{
			El:            acc,
			ID:            acc.ChildText("AccountID"),
			Description:   acc.ChildText("AccountDescription"),
			StandardAccID: acc.ChildText("StandardAccountID"),
			Type:          acc.ChildText("AccountType"),
			OpenDebit:     od,
			OpenCredit:    oc,
			CloseDebit:    cd,
			CloseCredit:   cc,
			Variation:     Round2((cd - cc) - (od - oc)),
			HasNonZero:    od != 0 || oc != 0 || cd != 0 || cc != 0,
		}
		mf.Accounts = append(mf.Accounts, item)
		if _, exists := mf.AccountMap[item.ID]; !exists && item.ID != "" {
			mf.AccountMap[item.ID] = item
		}
	}

	// 2.2 Taxonomies
	for _, tax := range el.Child("Taxonomies").ChildrenNamed("Taxonomy") {
		ref := tax.ChildText("TaxonomyReference")
		for _, te := range tax.ChildrenNamed("TaxonomyElement") {
			mf.Taxonomies = append(mf.Taxonomies, &TaxonomyElement{
				El:         te,
				Reference:  ref,
				Code:       te.ChildText("TaxonomyCode"),
				ClusterID:  te.ChildText("TaxonomyClusterID"),
				ClusterCtx: te.ChildText("TaxonomyClusterContextID"),
				AccountID:  te.ChildText("AccountID"),
			})
		}
	}

	// 2.3 Customers
	for _, c := range el.Child("Customers").ChildrenNamed("Customer") {
		cs := c.Child("CompanyStructure")
		addr := cs.Child("Address")
		item := &Partner{
			El:          c,
			CSEl:        cs,
			AddrEl:      addr,
			IsCustomer:  true,
			ID:          c.ChildText("CustomerID"),
			RegNo:       cs.ChildText("RegistrationNumber"),
			Name:        cs.ChildText("Name"),
			City:        addr.ChildText("City"),
			Country:     addr.ChildText("Country"),
			Address:     parseAddressString(addr),
			AccountID:   c.ChildText("AccountID"),
			SelfBilling: c.ChildText("SelfBillingIndicator"),
			OpenDebit:   c.ChildFloat("OpeningDebitBalance"),
			OpenCredit:  c.ChildFloat("OpeningCreditBalance"),
			CloseDebit:  c.ChildFloat("ClosingDebitBalance"),
			CloseCredit: c.ChildFloat("ClosingCreditBalance"),
		}
		item.HasNonZero = item.OpenDebit != 0 || item.OpenCredit != 0 || item.CloseDebit != 0 || item.CloseCredit != 0
		mf.Customers = append(mf.Customers, item)
		if item.ID != "" {
			mf.CustomerMap[item.ID] = item
		}
		if item.RegNo != "" {
			if _, exists := mf.CustomerMap[item.RegNo]; !exists {
				mf.CustomerMap[item.RegNo] = item
			}
		}
	}

	// 2.4 Suppliers
	for _, s := range el.Child("Suppliers").ChildrenNamed("Supplier") {
		cs := s.Child("CompanyStructure")
		addr := cs.Child("Address")
		item := &Partner{
			El:          s,
			CSEl:        cs,
			AddrEl:      addr,
			IsCustomer:  false,
			ID:          s.ChildText("SupplierID"),
			RegNo:       cs.ChildText("RegistrationNumber"),
			Name:        cs.ChildText("Name"),
			City:        addr.ChildText("City"),
			Country:     addr.ChildText("Country"),
			Address:     parseAddressString(addr),
			AccountID:   s.ChildText("AccountID"),
			SelfBilling: s.ChildText("SelfBillingIndicator"),
			OpenDebit:   s.ChildFloat("OpeningDebitBalance"),
			OpenCredit:  s.ChildFloat("OpeningCreditBalance"),
			CloseDebit:  s.ChildFloat("ClosingDebitBalance"),
			CloseCredit: s.ChildFloat("ClosingCreditBalance"),
		}
		item.HasNonZero = item.OpenDebit != 0 || item.OpenCredit != 0 || item.CloseDebit != 0 || item.CloseCredit != 0
		mf.Suppliers = append(mf.Suppliers, item)
		if item.ID != "" {
			mf.SupplierMap[item.ID] = item
		}
		if item.RegNo != "" {
			if _, exists := mf.SupplierMap[item.RegNo]; !exists {
				mf.SupplierMap[item.RegNo] = item
			}
		}
	}

	// 2.5 TaxTable
	for _, entry := range el.Child("TaxTable").ChildrenNamed("TaxTableEntry") {
		taxType := entry.ChildText("TaxType")
		entryDesc := entry.ChildText("Description")
		details := entry.ChildrenNamed("TaxCodeDetails")
		if len(details) == 0 {
			mf.Taxes = append(mf.Taxes, &TaxEntry{
				EntryEl:     entry,
				TaxType:     taxType,
				Description: entryDesc,
			})
		} else {
			for _, d := range details {
				desc := d.ChildText("Description")
				if desc == "" {
					desc = entryDesc
				}
				mf.Taxes = append(mf.Taxes, &TaxEntry{
					EntryEl:        entry,
					DetailEl:       d,
					TaxType:        taxType,
					TaxCode:        d.ChildText("TaxCode"),
					Description:    desc,
					EffectiveDate:  d.ChildText("EffectiveDate"),
					ExpirationDate: d.ChildText("ExpirationDate"),
					Percentage:     d.ChildFloat("TaxPercentage"),
					BaseRate:       d.ChildFloat("BaseRate"),
					Country:        d.ChildText("Country"),
					Region:         d.ChildText("Region"),
				})
			}
		}
	}

	// 2.6 UOMTable
	for _, u := range el.Child("UOMTable").ChildrenNamed("UOMTableEntry") {
		mf.UOMs = append(mf.UOMs, &UOMEntry{
			El:          u,
			Code:        u.ChildText("UnitOfMeasure"),
			Description: u.ChildText("Description"),
		})
	}

	// 2.7 AnalysisTypeTable
	for _, a := range el.Child("AnalysisTypeTable").ChildrenNamed("AnalysisTypeTableEntry") {
		mf.AnalysisTypes = append(mf.AnalysisTypes, &AnalysisTypeEntry{
			El:              a,
			AnalysisType:    a.ChildText("AnalysisType"),
			TypeDescription: a.ChildText("AnalysisTypeDescription"),
			AnalysisID:      a.ChildText("AnalysisID"),
			IDDescription:   a.ChildText("AnalysisIDDescription"),
		})
	}

	// 2.8 MovementTypeTable
	for _, m := range el.Child("MovementTypeTable").ChildrenNamed("MovementTypeTableEntry") {
		mf.MovementTypes = append(mf.MovementTypes, &MovementTypeEntry{
			El:           m,
			MovementType: m.ChildText("MovementType"),
			Description:  m.ChildText("Description"),
		})
	}

	// 2.9 Products
	for _, p := range el.Child("Products").ChildrenNamed("Product") {
		mf.Products = append(mf.Products, &Product{
			El:               p,
			Code:             p.ChildText("ProductCode"),
			GoodsServicesID:  p.ChildText("GoodsServicesID"),
			ProductGroup:     p.ChildText("ProductGroup"),
			Description:      p.ChildText("Description"),
			CommodityCode:    p.ChildText("ProductCommodityCode"),
			ProductNumber:    p.ChildText("ProductNumberCode"),
			ValuationMethod:  p.ChildText("ValuationMethod"),
			UOMBase:          p.ChildText("UOMBase"),
			UOMStandard:      p.ChildText("UOMStandard"),
			ConversionFactor: p.ChildText("UOMToUOMBaseConversionFactor"),
		})
	}

	// 2.10 PhysicalStock
	for _, ps := range el.Child("PhysicalStock").ChildrenNamed("PhysicalStockEntry") {
		sc := ps.Child("StockCharacteristics")
		mf.PhysicalStock = append(mf.PhysicalStock, &PhysicalStockEntry{
			El:             ps,
			WarehouseID:    ps.ChildText("WarehouseID"),
			LocationID:     ps.ChildText("LocationID"),
			ProductCode:    ps.ChildText("ProductCode"),
			StockAccountNo: ps.ChildText("StockAccountNo"),
			ProductType:    ps.ChildText("ProductType"),
			ProductStatus:  ps.ChildText("ProductStatus"),
			CommodityCode:  ps.ChildText("StockAccountCommodityCode"),
			OwnerID:        ps.ChildText("OwnerID"),
			UOM:            ps.ChildText("UOMPhysicalStock"),
			UnitPrice:      ps.ChildFloat("UnitPrice"),
			OpenQty:        ps.ChildFloat("OpeningStockQuantity"),
			OpenValue:      ps.ChildFloat("OpeningStockValue"),
			CloseQty:       ps.ChildFloat("ClosingStockQuantity"),
			CloseValue:     ps.ChildFloat("ClosingStockValue"),
			StockChar:      sc.ChildText("StockCharacteristic"),
			StockCharValue: sc.ChildText("StockCharacteristicValue"),
		})
	}

	// 2.11 Owners
	for _, o := range el.Child("Owners").ChildrenNamed("Owner") {
		cs := o.Child("CompanyStructure")
		addr := cs.Child("Address")
		mf.Owners = append(mf.Owners, &OwnerEntry{
			El:        o,
			CSEl:      cs,
			AddrEl:    addr,
			OwnerID:   o.ChildText("OwnerID"),
			RegNo:     cs.ChildText("RegistrationNumber"),
			Name:      cs.ChildText("Name"),
			City:      addr.ChildText("City"),
			Country:   addr.ChildText("Country"),
			AccountID: o.ChildText("AccountID"),
		})
	}

	// 2.12 Assets
	for _, a := range el.Child("Assets").ChildrenNamed("Asset") {
		sup := a.Child("AssetSupplier")
		val := a.Child("Valuations").Child("Valuation")
		mf.Assets = append(mf.Assets, &AssetEntry{
			El:               a,
			ValEl:            val,
			AssetID:          a.ChildText("AssetID"),
			AccountID:        a.ChildText("AccountID"),
			Description:      a.ChildText("Description"),
			SupplierID:       sup.ChildText("SupplierID"),
			SupplierName:     sup.ChildText("SupplierName"),
			AcquisitionDate:  a.ChildText("DateOfAcquisition"),
			StartUpDate:      a.ChildText("StartUpDate"),
			ValuationType:    val.ChildText("AssetValuationType"),
			ValuationClass:   val.ChildText("ValuationClass"),
			AcqCostBegin:     val.ChildFloat("AcquisitionAndProductionCostsBegin"),
			AcqCostEnd:       val.ChildFloat("AcquisitionAndProductionCostsEnd"),
			AssetLifeYear:    val.ChildText("AssetLifeYear"),
			BookValueBegin:   val.ChildFloat("BookValueBegin"),
			DepreciationMeth: val.ChildText("DepreciationMethod"),
			DepreciationPer:  val.ChildFloat("DepreciationForPeriod"),
			AccumDepr:        val.ChildFloat("AccumulatedDepreciation"),
			BookValueEnd:     val.ChildFloat("BookValueEnd"),
		})
	}

	return mf
}

func parseGeneralLedger(root *XMLNode, mf *MasterFiles) GeneralLedger {
	gle := root.Child("GeneralLedgerEntries")
	if gle == nil {
		return GeneralLedger{}
	}
	gl := GeneralLedger{
		El:              gle,
		DeclaredEntries: gle.ChildInt("NumberOfEntries"),
		DeclaredDebit:   Round2(gle.ChildFloat("TotalDebit")),
		DeclaredCredit:  Round2(gle.ChildFloat("TotalCredit")),
	}

	var calcD, calcC float64
	for _, j := range gle.ChildrenNamed("Journal") {
		jObj := &Journal{
			El:          j,
			ID:          j.ChildText("JournalID"),
			Description: j.ChildText("Description"),
			Type:        j.ChildText("Type"),
		}
		var jD, jC float64
		for _, tx := range j.ChildrenNamed("Transaction") {
			jObj.TxCount++
			txCust := tx.ChildText("CustomerID")
			if txCust == "0" {
				txCust = ""
			}
			txSup := tx.ChildText("SupplierID")
			if txSup == "0" {
				txSup = ""
			}
			txObj := &Transaction{
				El:          tx,
				ID:          tx.ChildText("TransactionID"),
				JournalID:   jObj.ID,
				JournalDesc: jObj.Description,
				Date:        tx.ChildText("TransactionDate"),
				GLDate:      tx.ChildText("GLPostingDate"),
				Description: tx.ChildText("Description"),
				CustomerID:  txCust,
				SupplierID:  txSup,
			}
			var txD, txC float64
			for _, ln := range tx.ChildrenNamed("TransactionLine") {
				jObj.LineCount++
				dAmt := parseAmountNode(ln.Child("DebitAmount"))
				cAmt := parseAmountNode(ln.Child("CreditAmount"))
				taxEl := ln.Child("TaxInformation")
				taxAmt := parseAmountNode(taxEl.Child("TaxAmount"))

				custID := ln.ChildText("CustomerID")
				supID := ln.ChildText("SupplierID")
				accID := ln.ChildText("AccountID")
				partnerID := ""
				partnerName := ""
				if custID != "" && custID != "0" {
					partnerID = custID
					if c, ok := mf.CustomerMap[custID]; ok {
						partnerName = c.Name
					}
				} else if supID != "" && supID != "0" {
					partnerID = supID
					if s, ok := mf.SupplierMap[supID]; ok {
						partnerName = s.Name
					}
				}
				accDesc := ""
				if a, ok := mf.AccountMap[accID]; ok {
					accDesc = a.Description
				}
				cur := dAmt.Currency
				if cur == "" {
					cur = cAmt.Currency
				}
				if cur == "" {
					cur = "RON"
				}
				if custID == "0" {
					custID = ""
				}
				if supID == "0" {
					supID = ""
				}

				lineObj := &GLLine{
					El:              ln,
					Tx:              txObj,
					RecordID:        ln.ChildText("RecordID"),
					JournalID:       jObj.ID,
					TransactionID:   txObj.ID,
					TransactionDate: txObj.Date,
					AccountID:       accID,
					AccountDesc:     accDesc,
					CustomerID:      custID,
					SupplierID:      supID,
					PartnerID:       partnerID,
					PartnerName:     partnerName,
					Description:     ln.ChildText("Description"),
					Debit:           dAmt.Amount,
					Credit:          cAmt.Amount,
					Currency:        cur,
					TaxType:         taxEl.ChildText("TaxType"),
					TaxCode:         taxEl.ChildText("TaxCode"),
					TaxAmount:       taxAmt.Amount,
				}
				txD += dAmt.Amount
				txC += cAmt.Amount
				txObj.Lines = append(txObj.Lines, lineObj)
				gl.Lines = append(gl.Lines, lineObj)
			}
			txObj.LineCount = len(txObj.Lines)
			txObj.TotalDebit = Round2(txD)
			txObj.TotalCredit = Round2(txC)
			txObj.Diff = Round2(txObj.TotalDebit - txObj.TotalCredit)
			txObj.IsBalanced = math.Abs(txObj.Diff) < 0.01

			jD += txObj.TotalDebit
			jC += txObj.TotalCredit
			calcD += txObj.TotalDebit
			calcC += txObj.TotalCredit
			gl.Transactions = append(gl.Transactions, txObj)
		}
		jObj.TotalDebit = Round2(jD)
		jObj.TotalCredit = Round2(jC)
		jObj.Diff = Round2(jObj.TotalDebit - jObj.TotalCredit)
		gl.Journals = append(gl.Journals, jObj)
	}
	gl.CalcDebit = Round2(calcD)
	gl.CalcCredit = Round2(calcC)
	return gl
}

func parseInvoices(container *XMLNode, kind string, mf *MasterFiles) InvoiceGroup {
	grp := InvoiceGroup{El: container, Kind: kind}
	if container == nil {
		return grp
	}
	grp.DeclaredEntries = container.ChildInt("NumberOfEntries")
	grp.DeclaredDebit = Round2(container.ChildFloat("TotalDebit"))
	grp.DeclaredCredit = Round2(container.ChildFloat("TotalCredit"))

	var totalNet, totalTax float64
	for _, inv := range container.ChildrenNamed("Invoice") {
		infoTag := "CustomerInfo"
		idTag := "CustomerID"
		if kind == "purchase" {
			infoTag = "SupplierInfo"
			idTag = "SupplierID"
		}
		infoEl := inv.Child(infoTag)
		partnerID := infoEl.ChildText(idTag)
		addrEl := infoEl.Child("BillingAddress")
		var partnerObj *Partner
		if kind == "sales" {
			partnerObj = mf.CustomerMap[partnerID]
		} else {
			partnerObj = mf.SupplierMap[partnerID]
		}
		partnerName := partnerID
		if partnerObj != nil && partnerObj.Name != "" {
			partnerName = partnerObj.Name
		}
		if partnerName == "" {
			partnerName = "—"
		}
		city := addrEl.ChildText("City")
		country := addrEl.ChildText("Country")
		if city == "" && partnerObj != nil {
			city = partnerObj.City
		}
		if country == "" && partnerObj != nil {
			country = partnerObj.Country
		}

		invObj := &Invoice{
			El:          inv,
			InfoEl:      infoEl,
			AddrEl:      addrEl,
			Kind:        kind,
			InvoiceNo:   inv.ChildText("InvoiceNo"),
			Date:        inv.ChildText("InvoiceDate"),
			Type:        inv.ChildText("InvoiceType"),
			AccountID:   inv.ChildText("AccountID"),
			PartnerID:   partnerID,
			PartnerName: partnerName,
			City:        city,
			Country:     country,
			SelfBilling: inv.ChildText("SelfBillingIndicator"),
			Currency:    "RON",
		}

		var net, tax float64
		for _, ln := range inv.ChildrenNamed("InvoiceLine") {
			amtObj := parseAmountNode(ln.Child("InvoiceLineAmount"))
			taxEl := ln.Child("TaxInformation")
			taxAmtObj := parseAmountNode(taxEl.Child("TaxAmount"))
			dc := ln.ChildText("DebitCreditIndicator")
			if amtObj.Currency != "" {
				invObj.Currency = amtObj.Currency
			}
			sign := 1.0
			if kind == "sales" && dc == "D" {
				sign = -1.0
			} else if kind == "purchase" && dc == "C" {
				sign = -1.0
			}
			signedNet := Round2(amtObj.Amount * sign)
			signedTax := Round2(taxAmtObj.Amount * sign)
			net += signedNet
			tax += signedTax

			lineCur := amtObj.Currency
			if lineCur == "" {
				lineCur = invObj.Currency
			}
			invObj.Lines = append(invObj.Lines, &InvoiceLine{
				El:           ln,
				Inv:          invObj,
				LineNumber:   ln.ChildText("LineNumber"),
				AccountID:    ln.ChildText("AccountID"),
				ProductCode:  ln.ChildText("ProductCode"),
				Description:  ln.ChildText("Description"),
				Quantity:     ln.ChildFloat("Quantity"),
				UnitPrice:    ln.ChildFloat("UnitPrice"),
				Amount:       amtObj.Amount,
				SignedAmount: signedNet,
				Currency:     lineCur,
				DC:           dc,
				TaxType:      taxEl.ChildText("TaxType"),
				TaxCode:      taxEl.ChildText("TaxCode"),
				TaxAmount:    taxAmtObj.Amount,
				SignedTax:    signedTax,
				TaxPointDate: ln.ChildText("TaxPointDate"),
			})
		}

		invObj.Net = Round2(net)
		invObj.Tax = Round2(tax)
		invObj.Gross = Round2(net + tax)
		invObj.LineCount = len(invObj.Lines)
		totalNet += invObj.Net
		totalTax += invObj.Tax
		grp.Invoices = append(grp.Invoices, invObj)
	}
	grp.TotalNet = Round2(totalNet)
	grp.TotalTax = Round2(totalTax)
	grp.TotalGross = Round2(totalNet + totalTax)
	return grp
}

func parsePayments(container *XMLNode, mf *MasterFiles) PaymentGroup {
	grp := PaymentGroup{El: container}
	if container == nil {
		return grp
	}
	grp.DeclaredEntries = container.ChildInt("NumberOfEntries")
	grp.DeclaredDebit = Round2(container.ChildFloat("TotalDebit"))
	grp.DeclaredCredit = Round2(container.ChildFloat("TotalCredit"))

	var totD, totC float64
	for _, pay := range container.ChildrenNamed("Payment") {
		payObj := &Payment{
			El:          pay,
			RefNo:       pay.ChildText("PaymentRefNo"),
			Date:        pay.ChildText("TransactionDate"),
			Method:      pay.ChildText("PaymentMethod"),
			Mechanism:   pay.ChildText("PaymentMechanism"),
			Description: pay.ChildText("Description"),
			Currency:    "RON",
		}
		var pD, pC float64
		for _, ln := range pay.ChildrenNamed("PaymentLine") {
			amtObj := parseAmountNode(ln.Child("PaymentLineAmount"))
			dc := ln.ChildText("DebitCreditIndicator")
			custID := ln.ChildText("CustomerID")
			supID := ln.ChildText("SupplierID")
			if amtObj.Currency != "" {
				payObj.Currency = amtObj.Currency
			}
			pID, pName := "", ""
			if custID != "" && custID != "0" {
				pID = custID
				if c, ok := mf.CustomerMap[custID]; ok {
					pName = c.Name
				}
			} else if supID != "" && supID != "0" {
				pID = supID
				if s, ok := mf.SupplierMap[supID]; ok {
					pName = s.Name
				}
			}
			if payObj.PartnerID == "" && pID != "" {
				payObj.PartnerID = pID
			}
			if payObj.PartnerName == "" && pName != "" {
				payObj.PartnerName = pName
			}
			if dc == "D" {
				pD += amtObj.Amount
			} else if dc == "C" {
				pC += amtObj.Amount
			}
			if custID == "0" {
				custID = ""
			}
			if supID == "0" {
				supID = ""
			}
			cur := amtObj.Currency
			if cur == "" {
				cur = payObj.Currency
			}
			payObj.Lines = append(payObj.Lines, &PaymentLine{
				El:          ln,
				Pay:         payObj,
				LineNumber:  ln.ChildText("LineNumber"),
				AccountID:   ln.ChildText("AccountID"),
				CustomerID:  custID,
				SupplierID:  supID,
				PartnerID:   pID,
				PartnerName: pName,
				DC:          dc,
				Amount:      amtObj.Amount,
				Currency:    cur,
			})
		}
		if payObj.PartnerName == "" {
			if payObj.PartnerID != "" {
				payObj.PartnerName = payObj.PartnerID
			} else {
				payObj.PartnerName = "—"
			}
		}
		payObj.Debit = Round2(pD)
		payObj.Credit = Round2(pC)
		payObj.Amount = Round2(math.Max(pD, pC))
		payObj.LineCount = len(payObj.Lines)
		totD += payObj.Debit
		totC += payObj.Credit
		grp.Payments = append(grp.Payments, payObj)
	}
	grp.TotalDebit = Round2(totD)
	grp.TotalCredit = Round2(totC)
	return grp
}

func parseMovements(container *XMLNode) MovementGroup {
	grp := MovementGroup{El: container}
	if container == nil {
		return grp
	}
	grp.DeclaredLines = container.ChildInt("NumberOfMovementLines")
	grp.TotalQtyReceived = container.ChildFloat("TotalQuantityReceived")
	grp.TotalQtyIssued = container.ChildFloat("TotalQuantityIssued")

	for _, sm := range container.ChildrenNamed("StockMovement") {
		mObj := &StockMovement{
			El:           sm,
			Reference:    sm.ChildText("MovementReference"),
			Date:         sm.ChildText("MovementDate"),
			PostingDate:  sm.ChildText("MovementPostingDate"),
			MovementType: sm.ChildText("MovementType"),
			SourceID:     sm.ChildText("SourceID"),
			SystemID:     sm.ChildText("SystemID"),
		}
		var qty, val float64
		for _, ln := range sm.ChildrenNamed("Line") {
			q := ln.ChildFloat("Quantity")
			bv := ln.ChildFloat("BookValue")
			qty += q
			val += bv
			mObj.Lines = append(mObj.Lines, &StockMovementLine{
				El:              ln,
				Mov:             mObj,
				LineNumber:      ln.ChildText("LineNumber"),
				AccountID:       ln.ChildText("AccountID"),
				TransactionID:   ln.ChildText("TransactionID"),
				ProductCode:     ln.ChildText("ProductCode"),
				StockAccountNo:  ln.ChildText("StockAccountNo"),
				Quantity:        q,
				UOM:             ln.ChildText("UnitOfMeasure"),
				BookValue:       bv,
				MovementSubType: ln.ChildText("MovementSubType"),
				Comments:        ln.ChildText("MovementComments"),
			})
		}
		mObj.LineCount = len(mObj.Lines)
		mObj.TotalQty = Round2(qty)
		mObj.TotalValue = Round2(val)
		grp.Movements = append(grp.Movements, mObj)
	}
	return grp
}

func parseAssetTransactions(container *XMLNode) AssetTxGroup {
	grp := AssetTxGroup{El: container}
	if container == nil {
		return grp
	}
	grp.DeclaredEntries = container.ChildInt("NumberOfAssetTransactions")
	var totalAmt float64
	for _, at := range container.ChildrenNamed("AssetTransaction") {
		sup := at.Child("Supplier")
		val := at.Child("AssetTransactionValuations").Child("AssetTransactionValuation")
		amt := val.ChildFloat("AssetTransactionAmount")
		totalAmt += amt
		grp.Transactions = append(grp.Transactions, &AssetTransaction{
			El:            at,
			ValEl:         val,
			TxID:          at.ChildText("AssetTransactionID"),
			AssetID:       at.ChildText("AssetID"),
			TxType:        at.ChildText("AssetTransactionType"),
			Description:   at.ChildText("Description"),
			TxDate:        at.ChildText("AssetTransactionDate"),
			TransactionID: at.ChildText("TransactionID"),
			SupplierID:    sup.ChildText("SupplierID"),
			SupplierName:  sup.ChildText("SupplierName"),
			ValuationType: val.ChildText("AssetValuationType"),
			AcqCostOnTx:   val.ChildFloat("AcquisitionAndProductionCostOnTransaction"),
			BookValueOnTx: val.ChildFloat("BookValueOnTransaction"),
			TxAmount:      amt,
		})
	}
	grp.TotalAmount = Round2(totalAmt)
	return grp
}

// ==================== MUTATORS ====================

func parseFloatSafe(s string) float64 {
	v, err := strconv.ParseFloat(strings.ReplaceAll(strings.TrimSpace(s), ",", "."), 64)
	if err != nil || math.IsNaN(v) || math.IsInf(v, 0) {
		return 0
	}
	return v
}

func (d *Document) UpdateHeaderField(field, value string, noms *nomenclatures.Store) {
	h := &d.Header
	if h.El == nil {
		return
	}
	comp := h.CompEl
	if comp == nil {
		comp = h.El.EnsureChild("Company", xsdOrder["Header"])
		h.CompEl = comp
	}

	switch field {
	case "version":
		h.Version = value
		h.El.SetChildText("AuditFileVersion", value, xsdOrder["Header"], false)
	case "country":
		h.Country = value
		h.El.SetChildText("AuditFileCountry", value, xsdOrder["Header"], false)
	case "region":
		h.Region = value
		h.El.SetChildText("AuditFileRegion", value, xsdOrder["Header"], false)
	case "dateCreated":
		h.DateCreated = value
		h.El.SetChildText("AuditFileDateCreated", value, xsdOrder["Header"], false)
	case "softwareCompany":
		h.SoftwareCompany = value
		h.El.SetChildText("SoftwareCompanyName", value, xsdOrder["Header"], false)
	case "softwareId":
		h.SoftwareID = value
		h.El.SetChildText("SoftwareID", value, xsdOrder["Header"], false)
	case "softwareVersion":
		h.SoftwareVersion = value
		h.El.SetChildText("SoftwareVersion", value, xsdOrder["Header"], false)
	case "currency":
		h.Currency = value
		h.El.SetChildText("DefaultCurrencyCode", value, xsdOrder["Header"], false)
	case "headerComment":
		h.HeaderComment = value
		h.El.SetChildText("HeaderComment", value, xsdOrder["Header"], false)
	case "segmentIndex":
		h.SegmentIndex = value
		h.El.SetChildText("SegmentIndex", value, xsdOrder["Header"], false)
	case "totalSegments":
		h.TotalSegments = value
		h.El.SetChildText("TotalSegmentsInsequence", value, xsdOrder["Header"], false)
	case "taxAccountingBasis":
		h.TaxAccountingBasis = value
		h.El.SetChildText("TaxAccountingBasis", value, xsdOrder["Header"], false)
	case "taxEntity":
		h.TaxEntity = value
		h.El.SetChildText("TaxEntity", value, xsdOrder["Header"], true)
	case "periodStart", "periodEnd":
		if h.SelEl == nil {
			h.SelEl = h.El.EnsureChild("SelectionCriteria", xsdOrder["Header"])
		}
		if field == "periodStart" {
			h.PeriodStart = value
			h.SelEl.SetChildText("SelectionStartDate", value, xsdOrder["SelectionCriteria"], false)
		} else {
			h.PeriodEnd = value
			h.SelEl.SetChildText("SelectionEndDate", value, xsdOrder["SelectionCriteria"], false)
		}
	case "company.cui":
		h.Company.CUI = value
		comp.SetChildText("RegistrationNumber", value, xsdOrder["Company"], false)
	case "company.name":
		h.Company.Name = value
		comp.SetChildText("Name", value, xsdOrder["Company"], false)
	case "company.addr.street", "company.addr.streetNo", "company.addr.city", "company.addr.region", "company.addr.country":
		if h.AddrEl == nil {
			h.AddrEl = comp.EnsureChild("Address", xsdOrder["Company"])
		}
		switch field {
		case "company.addr.street":
			h.Company.Street = value
			h.AddrEl.SetChildText("StreetName", value, xsdOrder["Address"], false)
		case "company.addr.streetNo":
			h.Company.StreetNo = value
			h.AddrEl.SetChildText("Number", value, xsdOrder["Address"], false)
		case "company.addr.city":
			h.Company.City = value
			h.AddrEl.SetChildText("City", value, xsdOrder["Address"], false)
		case "company.addr.region":
			h.Company.Region = value
			h.AddrEl.SetChildText("Region", value, xsdOrder["Address"], true)
		case "company.addr.country":
			h.Company.Country = value
			h.AddrEl.SetChildText("Country", value, xsdOrder["Address"], false)
		}
		h.Company.Address = parseAddressString(h.AddrEl)
	case "company.firstName", "company.lastName":
		if h.ContactEl == nil {
			h.ContactEl = comp.EnsureChild("Contact", xsdOrder["Company"])
		}
		if h.PersonEl == nil {
			h.PersonEl = h.ContactEl.EnsureChild("ContactPerson", xsdOrder["Contact"])
		}
		if field == "company.firstName" {
			h.Company.FirstName = value
			h.PersonEl.SetChildText("FirstName", value, xsdOrder["ContactPerson"], false)
		} else {
			h.Company.LastName = value
			h.PersonEl.SetChildText("LastName", value, xsdOrder["ContactPerson"], false)
		}
		h.Company.ContactName = strings.TrimSpace(h.Company.FirstName + " " + h.Company.LastName)
	case "company.telephone", "company.email":
		if h.ContactEl == nil {
			h.ContactEl = comp.EnsureChild("Contact", xsdOrder["Company"])
		}
		if field == "company.telephone" {
			h.Company.Telephone = value
			h.ContactEl.SetChildText("Telephone", value, xsdOrder["Contact"], false)
		} else {
			h.Company.Email = value
			h.ContactEl.SetChildText("Email", value, xsdOrder["Contact"], false)
		}
	case "company.iban":
		if h.BankEl == nil {
			h.BankEl = comp.EnsureChild("BankAccount", xsdOrder["Company"])
		}
		h.Company.IBAN = value
		h.BankEl.SetChildText("IBANNumber", value, []string{"IBANNumber", "BankAccountNumber"}, false)
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateAccountField(acc *Account, field, value string, noms *nomenclatures.Store) {
	if acc == nil || acc.El == nil {
		return
	}
	switch field {
	case "id":
		delete(d.MasterFiles.AccountMap, acc.ID)
		acc.ID = value
		d.MasterFiles.AccountMap[acc.ID] = acc
		acc.El.SetChildText("AccountID", value, xsdOrder["Account"], false)
	case "description":
		acc.Description = value
		acc.El.SetChildText("AccountDescription", value, xsdOrder["Account"], false)
	case "standardId":
		acc.StandardAccID = value
		acc.El.SetChildText("StandardAccountID", value, xsdOrder["Account"], true)
	case "type":
		acc.Type = value
		acc.El.SetChildText("AccountType", value, xsdOrder["Account"], false)
	case "openDebit":
		n := Round2(parseFloatSafe(value))
		acc.OpenDebit = n
		acc.El.SetChildText("OpeningDebitBalance", fmt.Sprintf("%.2f", n), xsdOrder["Account"], false)
	case "openCredit":
		n := Round2(parseFloatSafe(value))
		acc.OpenCredit = n
		acc.El.SetChildText("OpeningCreditBalance", fmt.Sprintf("%.2f", n), xsdOrder["Account"], false)
	case "closeDebit":
		n := Round2(parseFloatSafe(value))
		acc.CloseDebit = n
		acc.El.SetChildText("ClosingDebitBalance", fmt.Sprintf("%.2f", n), xsdOrder["Account"], false)
	case "closeCredit":
		n := Round2(parseFloatSafe(value))
		acc.CloseCredit = n
		acc.El.SetChildText("ClosingCreditBalance", fmt.Sprintf("%.2f", n), xsdOrder["Account"], false)
	}
	acc.Variation = Round2((acc.CloseDebit - acc.CloseCredit) - (acc.OpenDebit - acc.OpenCredit))
	acc.HasNonZero = acc.OpenDebit != 0 || acc.OpenCredit != 0 || acc.CloseDebit != 0 || acc.CloseCredit != 0
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdatePartnerField(p *Partner, field, value string, noms *nomenclatures.Store) {
	if p == nil || p.El == nil {
		return
	}
	order := xsdOrder["Supplier"]
	idTag := "SupplierID"
	if p.IsCustomer {
		order = xsdOrder["Customer"]
		idTag = "CustomerID"
	}
	if p.CSEl == nil {
		p.CSEl = p.El.EnsureChild("CompanyStructure", order)
	}
	switch field {
	case "id":
		p.ID = value
		p.El.SetChildText(idTag, value, order, false)
	case "name":
		p.Name = value
		p.CSEl.SetChildText("Name", value, xsdOrder["Company"], false)
	case "city":
		if p.AddrEl == nil {
			p.AddrEl = p.CSEl.EnsureChild("Address", xsdOrder["Company"])
		}
		p.City = value
		p.AddrEl.SetChildText("City", value, xsdOrder["Address"], false)
		p.Address = parseAddressString(p.AddrEl)
	case "country":
		if p.AddrEl == nil {
			p.AddrEl = p.CSEl.EnsureChild("Address", xsdOrder["Company"])
		}
		p.Country = value
		p.AddrEl.SetChildText("Country", value, xsdOrder["Address"], false)
		p.Address = parseAddressString(p.AddrEl)
	case "accountId":
		p.AccountID = value
		p.El.SetChildText("AccountID", value, order, false)
	case "openDebit":
		n := Round2(parseFloatSafe(value))
		p.OpenDebit = n
		p.El.SetChildText("OpeningDebitBalance", fmt.Sprintf("%.2f", n), order, false)
	case "openCredit":
		n := Round2(parseFloatSafe(value))
		p.OpenCredit = n
		p.El.SetChildText("OpeningCreditBalance", fmt.Sprintf("%.2f", n), order, false)
	case "closeDebit":
		n := Round2(parseFloatSafe(value))
		p.CloseDebit = n
		p.El.SetChildText("ClosingDebitBalance", fmt.Sprintf("%.2f", n), order, false)
	case "closeCredit":
		n := Round2(parseFloatSafe(value))
		p.CloseCredit = n
		p.El.SetChildText("ClosingCreditBalance", fmt.Sprintf("%.2f", n), order, false)
	}
	p.HasNonZero = p.OpenDebit != 0 || p.OpenCredit != 0 || p.CloseDebit != 0 || p.CloseCredit != 0
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateProductField(p *Product, field, value string, noms *nomenclatures.Store) {
	if p == nil || p.El == nil {
		return
	}
	switch field {
	case "code":
		p.Code = value
		p.El.SetChildText("ProductCode", value, xsdOrder["Product"], false)
	case "description":
		p.Description = value
		p.El.SetChildText("Description", value, xsdOrder["Product"], false)
	case "commodityCode":
		p.CommodityCode = value
		p.El.SetChildText("ProductCommodityCode", value, xsdOrder["Product"], false)
	case "uomBase":
		p.UOMBase = value
		p.El.SetChildText("UOMBase", value, xsdOrder["Product"], false)
	case "uomStandard":
		p.UOMStandard = value
		p.El.SetChildText("UOMStandard", value, xsdOrder["Product"], false)
	case "conversionFactor":
		p.ConversionFactor = value
		p.El.SetChildText("UOMToUOMBaseConversionFactor", value, xsdOrder["Product"], false)
	case "productGroup":
		p.ProductGroup = value
		p.El.SetChildText("ProductGroup", value, xsdOrder["Product"], true)
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateTaxField(t *TaxEntry, field, value string, noms *nomenclatures.Store) {
	if t == nil {
		return
	}
	if field == "taxType" && t.EntryEl != nil {
		t.TaxType = value
		t.EntryEl.SetChildText("TaxType", value, xsdOrder["TaxTableEntry"], false)
	} else if t.DetailEl != nil {
		switch field {
		case "taxCode":
			t.TaxCode = value
			t.DetailEl.SetChildText("TaxCode", value, xsdOrder["TaxCodeDetails"], false)
		case "description":
			t.Description = value
			t.DetailEl.SetChildText("Description", value, xsdOrder["TaxCodeDetails"], false)
		case "percentage":
			n := Round2(parseFloatSafe(value))
			t.Percentage = n
			t.DetailEl.SetChildText("TaxPercentage", fmt.Sprintf("%.2f", n), xsdOrder["TaxCodeDetails"], false)
		case "baseRate":
			n := parseFloatSafe(value)
			t.BaseRate = n
			t.DetailEl.SetChildText("BaseRate", fmt.Sprintf("%.4f", n), xsdOrder["TaxCodeDetails"], false)
		case "country":
			t.Country = value
			t.DetailEl.SetChildText("Country", value, xsdOrder["TaxCodeDetails"], false)
		}
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateUOMField(u *UOMEntry, field, value string, noms *nomenclatures.Store) {
	if u == nil || u.El == nil {
		return
	}
	if field == "code" {
		u.Code = value
		u.El.SetChildText("UnitOfMeasure", value, xsdOrder["UOMTableEntry"], false)
	} else if field == "description" {
		u.Description = value
		u.El.SetChildText("Description", value, xsdOrder["UOMTableEntry"], false)
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateTransactionField(tx *Transaction, field, value string, noms *nomenclatures.Store) {
	if tx == nil || tx.El == nil {
		return
	}
	switch field {
	case "id":
		tx.ID = value
		for _, l := range tx.Lines {
			l.TransactionID = value
		}
		tx.El.SetChildText("TransactionID", value, xsdOrder["Transaction"], false)
	case "date":
		tx.Date = value
		for _, l := range tx.Lines {
			l.TransactionDate = value
		}
		tx.El.SetChildText("TransactionDate", value, xsdOrder["Transaction"], false)
	case "glDate":
		tx.GLDate = value
		tx.El.SetChildText("GLPostingDate", value, xsdOrder["Transaction"], false)
	case "description":
		tx.Description = value
		tx.El.SetChildText("Description", value, xsdOrder["Transaction"], false)
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateGLLineField(ln *GLLine, field, value string, noms *nomenclatures.Store) {
	if ln == nil || ln.El == nil {
		return
	}
	switch field {
	case "accountId":
		ln.AccountID = value
		if a, ok := d.MasterFiles.AccountMap[value]; ok {
			ln.AccountDesc = a.Description
		} else {
			ln.AccountDesc = ""
		}
		ln.El.SetChildText("AccountID", value, xsdOrder["TransactionLine"], false)
	case "description":
		ln.Description = value
		ln.El.SetChildText("Description", value, xsdOrder["TransactionLine"], false)
	case "debit":
		n := Round2(parseFloatSafe(value))
		ln.Debit = n
		ln.El.SetAmountWrapper("DebitAmount", n, ln.Currency, xsdOrder["TransactionLine"], true)
		d.RecalcGL()
	case "credit":
		n := Round2(parseFloatSafe(value))
		ln.Credit = n
		ln.El.SetAmountWrapper("CreditAmount", n, ln.Currency, xsdOrder["TransactionLine"], true)
		d.RecalcGL()
	case "taxCode":
		ln.TaxCode = value
		taxEl := ln.El.EnsureChild("TaxInformation", xsdOrder["TransactionLine"])
		taxEl.SetChildText("TaxCode", value, xsdOrder["TaxInformation"], false)
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) RecalcGL() {
	gl := &d.GeneralLedger
	jMap := make(map[string]*Journal, len(gl.Journals))
	for _, j := range gl.Journals {
		j.TotalDebit = 0
		j.TotalCredit = 0
		jMap[j.ID] = j
	}
	var calcD, calcC float64
	for _, tx := range gl.Transactions {
		var td, tc float64
		for _, l := range tx.Lines {
			td += l.Debit
			tc += l.Credit
		}
		tx.TotalDebit = Round2(td)
		tx.TotalCredit = Round2(tc)
		tx.Diff = Round2(tx.TotalDebit - tx.TotalCredit)
		tx.IsBalanced = math.Abs(tx.Diff) < 0.01
		calcD += tx.TotalDebit
		calcC += tx.TotalCredit
		if j, ok := jMap[tx.JournalID]; ok {
			j.TotalDebit = Round2(j.TotalDebit + tx.TotalDebit)
			j.TotalCredit = Round2(j.TotalCredit + tx.TotalCredit)
			j.Diff = Round2(j.TotalDebit - j.TotalCredit)
		}
	}
	gl.CalcDebit = Round2(calcD)
	gl.CalcCredit = Round2(calcC)
}

func (d *Document) SyncGLTotals(noms *nomenclatures.Store) (oldD, oldC, newD, newC float64) {
	gl := &d.GeneralLedger
	oldD, oldC = gl.DeclaredDebit, gl.DeclaredCredit
	d.RecalcGL()
	gl.DeclaredDebit = gl.CalcDebit
	gl.DeclaredCredit = gl.CalcCredit
	if gl.El != nil {
		gl.El.SetChildText("TotalDebit", fmt.Sprintf("%.2f", gl.CalcDebit), nil, false)
		gl.El.SetChildText("TotalCredit", fmt.Sprintf("%.2f", gl.CalcCredit), nil, false)
	}
	d.Audit = RunAudit(d, noms)
	return oldD, oldC, gl.DeclaredDebit, gl.DeclaredCredit
}

func (d *Document) UpdateInvoiceField(inv *Invoice, field, value string, noms *nomenclatures.Store) {
	if inv == nil || inv.El == nil {
		return
	}
	switch field {
	case "invoiceNo":
		inv.InvoiceNo = value
		inv.El.SetChildText("InvoiceNo", value, xsdOrder["Invoice"], false)
	case "date":
		inv.Date = value
		inv.El.SetChildText("InvoiceDate", value, xsdOrder["Invoice"], false)
	case "type":
		inv.Type = value
		inv.El.SetChildText("InvoiceType", value, xsdOrder["Invoice"], false)
	case "accountId":
		inv.AccountID = value
		inv.El.SetChildText("AccountID", value, xsdOrder["Invoice"], false)
	case "partnerId":
		inv.PartnerID = value
		if inv.InfoEl != nil {
			tag := "CustomerID"
			if inv.Kind == "purchase" {
				tag = "SupplierID"
			}
			inv.InfoEl.SetChildText(tag, value, []string{tag, "BillingAddress"}, false)
		}
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateInvoiceLineField(inv *Invoice, ln *InvoiceLine, field, value string, noms *nomenclatures.Store) {
	if inv == nil || ln == nil || ln.El == nil {
		return
	}
	grp := &d.SourceDocuments.SalesInvoices
	if inv.Kind == "purchase" {
		grp = &d.SourceDocuments.PurchaseInvoices
	}
	switch field {
	case "accountId":
		ln.AccountID = value
		ln.El.SetChildText("AccountID", value, xsdOrder["InvoiceLine"], false)
	case "description":
		ln.Description = value
		ln.El.SetChildText("Description", value, xsdOrder["InvoiceLine"], false)
	case "quantity":
		n := parseFloatSafe(value)
		ln.Quantity = n
		ln.El.SetChildText("Quantity", fmt.Sprintf("%.6f", n), xsdOrder["InvoiceLine"], false)
	case "unitPrice":
		n := Round2(parseFloatSafe(value))
		ln.UnitPrice = n
		ln.El.SetChildText("UnitPrice", fmt.Sprintf("%.2f", n), xsdOrder["InvoiceLine"], false)
	case "amount":
		n := Round2(math.Abs(parseFloatSafe(value)))
		ln.Amount = n
		ln.El.SetAmountWrapper("InvoiceLineAmount", n, ln.Currency, xsdOrder["InvoiceLine"], false)
		recalcInvoiceGroup(inv, grp)
	case "taxAmount":
		n := Round2(math.Abs(parseFloatSafe(value)))
		ln.TaxAmount = n
		taxEl := ln.El.EnsureChild("TaxInformation", xsdOrder["InvoiceLine"])
		taxEl.SetAmountWrapper("TaxAmount", n, ln.Currency, xsdOrder["TaxInformation"], false)
		recalcInvoiceGroup(inv, grp)
	case "taxCode":
		ln.TaxCode = value
		taxEl := ln.El.EnsureChild("TaxInformation", xsdOrder["InvoiceLine"])
		taxEl.SetChildText("TaxCode", value, xsdOrder["TaxInformation"], false)
	case "dc":
		ln.DC = value
		ln.El.SetChildText("DebitCreditIndicator", value, xsdOrder["InvoiceLine"], false)
		recalcInvoiceGroup(inv, grp)
	}
	d.Audit = RunAudit(d, noms)
}

func recalcInvoiceGroup(inv *Invoice, grp *InvoiceGroup) {
	var net, tax float64
	for _, l := range inv.Lines {
		sign := 1.0
		if inv.Kind == "sales" && l.DC == "D" {
			sign = -1.0
		} else if inv.Kind == "purchase" && l.DC == "C" {
			sign = -1.0
		}
		l.SignedAmount = Round2(l.Amount * sign)
		l.SignedTax = Round2(l.TaxAmount * sign)
		net += l.SignedAmount
		tax += l.SignedTax
	}
	inv.Net = Round2(net)
	inv.Tax = Round2(tax)
	inv.Gross = Round2(net + tax)

	var gn, gt float64
	for _, i := range grp.Invoices {
		gn += i.Net
		gt += i.Tax
	}
	grp.TotalNet = Round2(gn)
	grp.TotalTax = Round2(gt)
	grp.TotalGross = Round2(gn + gt)
}

func (d *Document) UpdatePaymentField(p *Payment, field, value string, noms *nomenclatures.Store) {
	if p == nil || p.El == nil {
		return
	}
	switch field {
	case "refNo":
		p.RefNo = value
		p.El.SetChildText("PaymentRefNo", value, xsdOrder["Payment"], false)
	case "date":
		p.Date = value
		p.El.SetChildText("TransactionDate", value, xsdOrder["Payment"], false)
	case "method":
		p.Method = value
		p.El.SetChildText("PaymentMethod", value, xsdOrder["Payment"], false)
	case "description":
		p.Description = value
		p.El.SetChildText("Description", value, xsdOrder["Payment"], false)
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdatePaymentLineField(p *Payment, ln *PaymentLine, field, value string, noms *nomenclatures.Store) {
	if p == nil || ln == nil || ln.El == nil {
		return
	}
	switch field {
	case "accountId":
		ln.AccountID = value
		ln.El.SetChildText("AccountID", value, xsdOrder["PaymentLine"], false)
	case "dc":
		ln.DC = value
		ln.El.SetChildText("DebitCreditIndicator", value, xsdOrder["PaymentLine"], false)
		recalcPaymentGroup(p, &d.SourceDocuments.Payments)
	case "amount":
		n := Round2(parseFloatSafe(value))
		ln.Amount = n
		ln.El.SetAmountWrapper("PaymentLineAmount", n, ln.Currency, xsdOrder["PaymentLine"], false)
		recalcPaymentGroup(p, &d.SourceDocuments.Payments)
	}
	d.Audit = RunAudit(d, noms)
}

func recalcPaymentGroup(p *Payment, grp *PaymentGroup) {
	var pd, pc float64
	for _, l := range p.Lines {
		if l.DC == "D" {
			pd += l.Amount
		} else if l.DC == "C" {
			pc += l.Amount
		}
	}
	p.Debit = Round2(pd)
	p.Credit = Round2(pc)
	p.Amount = Round2(math.Max(pd, pc))
	var gd, gc float64
	for _, pay := range grp.Payments {
		gd += pay.Debit
		gc += pay.Credit
	}
	grp.TotalDebit = Round2(gd)
	grp.TotalCredit = Round2(gc)
}

func (d *Document) UpdateStockMovementField(m *StockMovement, field, value string, noms *nomenclatures.Store) {
	if m == nil || m.El == nil {
		return
	}
	switch field {
	case "reference":
		m.Reference = value
		m.El.SetChildText("MovementReference", value, xsdOrder["StockMovement"], false)
	case "date":
		m.Date = value
		m.El.SetChildText("MovementDate", value, xsdOrder["StockMovement"], false)
	case "movementType":
		m.MovementType = value
		m.El.SetChildText("MovementType", value, xsdOrder["StockMovement"], false)
	}
	d.Audit = RunAudit(d, noms)
}

func (d *Document) UpdateAssetTxField(at *AssetTransaction, field, value string, noms *nomenclatures.Store) {
	if at == nil || at.El == nil {
		return
	}
	switch field {
	case "txId":
		at.TxID = value
		at.El.SetChildText("AssetTransactionID", value, xsdOrder["AssetTransaction"], false)
	case "assetId":
		at.AssetID = value
		at.El.SetChildText("AssetID", value, xsdOrder["AssetTransaction"], false)
	case "txType":
		at.TxType = value
		at.El.SetChildText("AssetTransactionType", value, xsdOrder["AssetTransaction"], false)
	case "date":
		at.TxDate = value
		at.El.SetChildText("AssetTransactionDate", value, xsdOrder["AssetTransaction"], false)
	case "description":
		at.Description = value
		at.El.SetChildText("Description", value, xsdOrder["AssetTransaction"], false)
	}
	d.Audit = RunAudit(d, noms)
}
