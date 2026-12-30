# Termeni și Condiții de Utilizare — FacturaFlow D406-Viewer

Prin descărcarea, instalarea, deschiderea sau utilizarea aplicației **FacturaFlow D406-Viewer** („Programul”), confirmați că ați citit, înțeles și acceptat integral prezentele Termeni și Condiții de Utilizare. Dacă nu sunteți de acord cu aceste condiții, vă rugăm să nu utilizați Programul.

---

## 1. Scopul exclusiv al Programului (Testare și Depanare)

Programul este un instrument tehnic destinat **exclusiv scopurilor de vizualizare, testare, diagnosticare și soluționare a problemelor tehnice** care apar la validarea și transmiterea declarației informative **D406 (SAF-T)**, în special în situațiile în care **DUKIntegrator** raportează multiple erori care nu par să aibă sens și este necesară izolarea rapidă a cauzei.

---

## 2. O declarație modificată NU este o soluție completă și NU este recomandată

> [!CAUTION]
> **O declarație D406 (fișier XML) modificată cu ajutorul acestui Program NU reprezintă o soluție completă și NU este recomandată pentru depunerea finală către ANAF.**

- Editarea directă a fișierului XML în Program are **exclusiv rol de testare punctuală** (pentru a verifica ipoteze de eroare în DUKIntegrator și a identifica exact câmpul, contul sau documentul problemă).
- Odată identificată cauza erorii, **corecțiile reale și definitive trebuie efectuate întotdeauna în aplicația sursă de contabilitate / ERP**, urmată de regenerarea completă și coerentă a declarației D406 din sistemul contabil.
- Modificarea manuală a fișierului XML fără actualizarea evidenței contabile din aplicația sursă poate introduce discrepanțe între declarația depusă la ANAF, balanța de verificare și registrele contabile ale entității.

---

## 3. Exonerare totală de răspundere a Dezvoltatorului

**Dezvoltatorul software-ului nu își asumă absolut niciun fel de răspundere** — fiscală, contabilă, juridică, financiară sau de orice altă natură — pentru:

1. **Conținutul, integritatea, corectitudinea sau validitatea fișierelor XML** vizualizate, editate, salvate sau exportate cu ajutorul acestui Program;
2. **Orice decizie de a depune** la ANAF un fișier XML modificat prin Program;
3. **Eventuale amenzi, penalități, dobânzi, respingeri** ale declarației D406 în DUKIntegrator sau pe portalul ANAF, controale fiscale ori alte consecințe legale sau financiare rezultate din utilizarea Programului;
4. **Pierderea sau coruperea datelor** (utilizatorul are obligația de a păstra copii de siguranță / backup ale fișierelor XML originale înainte de orice editare);
5. **Modificări ulterioare ale schemei XSD sau nomenclatoarelor ANAF** apărute după data de suport afișată în Program (`16.02.2026`, versiunea `4.1.16`).

---

## 4. Responsabilitatea exclusivă a Utilizatorului

Utilizatorul își asumă integral și exclusiv responsabilitatea pentru:
- Realizarea de copii de siguranță (backup) înainte de editarea oricărui fișier XML;
- Verificarea și validarea oricărui fișier D406 cu instrumentele oficiale ANAF (**DUKIntegrator**);
- Corectarea datelor la sursă în programul de contabilitate / ERP înainte de depunerea oficială;
- Respectarea legislației fiscale și contabile aplicabile.

---

## 5. Licență și Utilizare Comercială

Utilizarea Programului într-un **spațiu comercial** (uz intern al companiilor, cabinetelor de contabilitate sau departamentelor financiare) este permisă gratuit, **fără dreptul de vânzare, revânzare sau comercializare** a Programului, conform fișierului [LICENSE](LICENSE).
