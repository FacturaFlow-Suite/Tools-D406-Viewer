package nomenclatures

import "testing"

func TestLoadAndLookups(t *testing.T) {
	store, err := Default()
	if err != nil {
		t.Fatalf("Default() failed: %v", err)
	}

	if len(store.Core.VATCodes) < 900 {
		t.Fatalf("expected >= 900 VAT codes, got %d", len(store.Core.VATCodes))
	}
	if len(store.Core.WHTCodes) < 150 {
		t.Fatalf("expected >= 150 WHT codes, got %d", len(store.Core.WHTCodes))
	}
	if len(store.UOMs) < 2000 {
		t.Fatalf("expected >= 2000 UOMs, got %d", len(store.UOMs))
	}
	if len(store.NC8) < 9000 {
		t.Fatalf("expected >= 9000 NC8 codes, got %d", len(store.NC8))
	}
	if len(store.Plans) != 10 {
		t.Fatalf("expected 10 Chart of Accounts plans, got %d", len(store.Plans))
	}

	if _, ok := store.LookupHeaderComment("L"); !ok {
		t.Error("expected HeaderComment 'L' to be valid")
	}
	if _, ok := store.LookupTaxBasis("A"); !ok {
		t.Error("expected TaxAccountingBasis 'A' to be valid")
	}
	if _, ok := store.LookupInvoiceType("380"); !ok {
		t.Error("expected InvoiceType '380' to be valid")
	}
	if _, ok := store.LookupPaymentMethod("03"); !ok {
		t.Error("expected PaymentMethod '03' to be valid")
	}
	if _, ok := store.LookupCurrency("RON"); !ok {
		t.Error("expected Currency 'RON' to be valid")
	}
	if _, ok := store.LookupCountry("RO"); !ok {
		t.Error("expected Country 'RO' to be valid")
	}
	if _, ok := store.LookupRORegion("RO-B"); !ok {
		t.Error("expected RO region 'RO-B' to be valid")
	}
	if _, ok := store.LookupStockMovement("10"); !ok {
		t.Error("expected StockMovement '10' to be valid")
	}
	if _, ok := store.LookupAssetMovement("10"); !ok {
		t.Error("expected AssetMovement '10' to be valid")
	}
	if _, ok := store.LookupStandardAccount("A", "4111"); !ok {
		t.Error("expected standard account '4111' in plan A")
	}

	// Search test
	res := store.Search("vat", "310301")
	if len(res) == 0 {
		t.Error("expected VAT search for 310301 to return results")
	}
	if len(store.Catalogs()) < 25 {
		t.Errorf("expected >= 25 catalogs, got %d", len(store.Catalogs()))
	}
}
