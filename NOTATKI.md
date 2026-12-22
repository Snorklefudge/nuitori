# Nuitori (dawniej Haft / Stitchforge) — notatki projektu

Program do zamiany zdjęć i plików SVG na pliki `.pes` dla Brother Innov-is NV880E (nici Madeira Polyneon).

## Uruchamianie
- Wersja deweloperska: `src-tauri\target\release\nuitori.exe` (można przeciągnąć plik na ikonę albo na okno).
- Wersja zainstalowana (instalator / updater): `%LOCALAPPDATA%\Nuitori\nuitori.exe`.
- Projekt: `.nui` (stare `.sfg` / `.haft` też się otwierają). Przykładowe pliki: `samples/`. Wydanie: `scripts/release.py`.
- Budowanie (po zmianach w kodzie; program musi być zamknięty):
  `npx tauri build --no-bundle` w folderze `E:\AI\haft`.
- Tryb deweloperski z podglądem zmian na żywo: `npm run tauri dev`.

## Stan na 21.11.2026
- Zapis PES sprawdzony na maszynie (wymiary, kolory, wyśrodkowanie OK).
- Zdjęcia: redukcja do N nici z „Moich nici”, usuwanie tła (pipeta), min. detal.
- SVG: wypełnienia, obrysy (ścieg prosty / satyna), tekst → krzywe, wycinanie zakrytych części.
- Zaznaczenie (zdjęcia): różdżka i lasso na oryginale, Shift dodaje, Alt odejmuje, Odwróć, A czyści, Ctrl+I odwraca; wyszywany tylko zaznaczony obszar.
- Nawigacja jak w Blenderze: kółko, środkowy przycisk (przesuwanie), Ctrl+środkowy (zoom), Home, Num ./+/-/1/2/4/8; oryginał też ma zoom.
- Cofanie/ponawianie (Ctrl+Z / Ctrl+Shift+Z): ustawienia, zaznaczenie, zmiany obiektów; historia w backendzie (limit kroków + 512 MB).
- Ustawienia (Ctrl+,): nawigacja, liczba kroków cofania, edytowalne skróty (domyślne z Blendera 5.2 użytkownika).
- Projekt .sfg (stare .haft też się otwierają; Ctrl+S / Ctrl+Shift+S, otwieranie jak obrazów): JSON z osadzonym oryginałem, ustawieniami, zaznaczeniem i obiektami (maski PNG / linie, nić, ścieg, kąt, widoczność). Opis formatu: src-tauri/src/project.rs. Eksport PES: F5 (jak eksport FBX w Blenderze).
- Pasek opcji narzędzia nad widokiem (jak Tool Settings w Blenderze).
- Edytor oryginału: gumka (Shift+E), „Wytnij tło na stałe” (pipeta), wymaż/przywróć zaznaczone (Delete), eksport „PNG bez tła”. Maska `keep` w projekcie.
- Warstwy: Oryginał (rastrowa, obiekty automatyczne) + warstwy haftu (obiekty rysowane). Kolejność warstw = kolejność szycia; ukrycie warstwy = nie szyje.
- Rysowanie na warstwach haftu (pióro: klik = punkt, przeciągnięcie = łuk): ścieg prosty, satyna po osi, satyna szynowa, wypełnienie (Shift+1/2/3/4).
- Krzywe Béziera jak w Blenderze (src/lib/curves.js + editor.js): Tab = Edit Mode; typy uchwytów Automatyczny/Wektor/Wyrównany/Wolny (V);
  G/R/S/Alt+S z osiami X/Y, wpisywaniem wartości i przyciąganiem (Ctrl); E wyciąga, Ctrl+klik dodaje, prostokąt zaznacza;
  PPM = menu (podziel, usuń, rozpuść, zamknij/otwórz, odwróć kierunek, zwężenie satyny). Object Mode: G/R/S całego kształtu, Shift+D duplikuje.
  Widoki Haft/Kolory/Oryginał: Ctrl+Tab.
- Obiekty: lista z widocznością, przeciąganiem i strzałkami (kolejność), nicią i rodzajem ściegu na obiekt.
- Ściegi: Auto (satyna dla napisów), Tatami, Konturowe, Gradient, Sierść, Kratka, Satyna, Prosty.
- UI w stylu Blendera (Tauri + Svelte): podgląd na żywo, tryb „Obok” (oryginał obok haftu), skala 1:1 po kalibracji kartą, cennik, karta haftu.

## Do sprawdzenia na maszynie
- Nowe ściegi (konturowe, gradient, sierść, kratka, satyna napisów) — jeszcze nie szyte.
- Gęstość i kompensacja na koszulce (preset „Koszulka”).

## Znane ograniczenia
- Satyna na literach z rozwidleniami (A, K, X) bywa chaotyczna.
- Zdjęcia z drobnymi detalami dają dużo obcięć nici.
- Maszyna pokazuje kody Madeiry przeliczone z palety Brothera (np. 1747 → 1917); właściwe numery są na karcie haftu.

## Plan
4. Wycinanie: SAM (klik → zaznaczenie AI, model do pobrania).
5. Własne designy: rysowanie (pióro, kształty, tekst z satyną), obiekty wektorowe w projekcie, parametry ściegu na obiekt (gęstość, podkład, kompensacja), projekty bez obrazu.
Później: mniej obcięć przy zdjęciach, kody Madeira w pliku (PES v6), lepsza satyna na rozwidleniach.

## Sesja: tekst, wypalanie, gęstość, angielski
- Język: domyślnie angielski; Ustawienia → Język (po restarcie). Teksty w kodzie po polsku = klucze, `src/lib/i18n.js` (EN). Backend mówi po angielsku, `tb()` tłumaczy nazwy/kroki cofania na PL.
- Vector.subs: dodatkowe zamknięte kontury (dziury, litery), maska parzysto-nieparzysta. Krzywe w edytorze: 0 główna, 1 szyna, 2+ subs.
- Tekst (Shift+5): czcionki systemowe przez usvg/fontdb (`shapes.rs`), jeden obiekt na napis, ścieg Auto.
- Wypal obraz (Edycja / pasek przy obiekcie z obrazu): maski → obrys (iso_lines + Douglas–Peucker, narożniki > 50° ostre) → nowa warstwa „Baked”, Oryginał ukryty.
- Wypełnienie: pióro / prostokąt / elipsa (Shift = kwadrat/koło).
- Gęstość (Shift+G): komórki 1 mm²; nić > 6 mm/mm² lub > 10 wkłuć = pomarańcz, > 9 / > 15 = czerwień.
- Satyna w Edit Mode: S = szerokość punktów, Alt+S = skala. Szyny: E na końcu albo na całym szczeblu wyciąga oba.
- Paleta nici na dole: klik = nić zaznaczonego obiektu albo do rysowania.

## Sesja: pusty projekt, tekst edytowalny, przeciąganie
- Naprawione: kontury dodatkowe (`subs`) miały w edytorze numer krzywej 2+ nawet bez szyny → tekst i wypalone obiekty nie dawały się ruszyć. Teraz numer = indeks w `curves(v)`.
- Nowy projekt (Ctrl+N): źródło = przezroczysty PNG 1×1 (`Source::is_blank`), bez segmentacji, warstwa „Layer 1”.
- Tekst: `Vector.text` (TextSpec) — panel Obiekt zmienia treść/czcionkę/wysokość/odstęp liter (`set_text`, kształt od nowa w środku ramki). Domyślnie tatami.
- Wypełnienia szyte kawałek po kawałku od lewej (litery, plamy) — mniej przeskoków.
- Object Mode: lewy na obiekcie warstwy haftu przeciąga go (ramka trafienia = bbox).
- Ustawienia → Rysowanie: po narysowaniu od razu Edit Mode (domyślnie wł.).
- Paleta: Moje/Wszystkie, użyte w projekcie z przodu, kolejność wg barwy, kółko przewija, Shift+klik = tylko nić do rysowania.

## Sesja: schowek, zamykanie, import obrazu
- Ctrl+R / F5 nie przeładowują okna. NumField `flex: none` (zgniatał się w oknie ustawień).
- Kursor Edit Mode: własny krzyżyk SVG (czarny z białą obwódką).
- Tekst: `set_text` liczy środek z punktów kształtu (`shapes::center`), nie z ramki maski — tekst już nie „zjeżdża”.
- Ctrl+C / Ctrl+V: `copy_objects` / `paste_objects`; obiekty z obrazu kopiowane jako wypalone; wklejanie pod kursorem.
- `Core.dirty` + `is_dirty`; zamknięcie okna / Nowy / Otwórz pytają o zapis (capability `core:window:allow-destroy`).
- Upuszczony obraz na otwarty projekt = nowy Oryginał (`open_file(import: true)`), warstwy haftu zostają, historia cofania od nowa.

## Czcionki Ink/Stitch (plan)
- Instalacja: `%APPDATA%\inkscape\extensions\inkstitch\inkstitch\fonts\<font>\` — `font.json` (name, size, units_per_em, leading, horiz_adv_x, kerning_pairs, min/max_scale, letter_case) + `→.svg` (i czasem `←.svg`).
- Glif = `<g inkscape:label="GlyphLayer-X" inkscape:groupmode="layer">`; ścieżki: `inkstitch:satin_column="True"` → d: 2 pierwsze podścieżki = szyny, reszta = szczeble; stroke z dasharray = ścieg prosty; fill = wypełnienie. Jednostki: px (96 dpi).
- Mapowanie: kolumna satyny → nasza satyna szynowa (podział szyn w miejscach szczebli), reszta → running / fill. Napis jako osobna warstwa (grupa).

## Sesja: stały tamborek, przesuwanie obrazu, waluta
- Środek tamborka = (0, 0) świata (Viewport `dc` stałe). Obiekty Oryginału przesuwane w `recompute` o (img_x − W/2, img_y − H/2); `Core.img_shift` (też w Snap) pamięta, o ile już są przesunięte.
- Projekt VERSION 2; przy wczytaniu v1 wszystko przesuwane z układu obrazu do układu tamborka.
- Przesuwanie obrazu: LPM / G na obiekcie z obrazu zmienia `params.img_x/img_y`. Shift+D na obiekcie z obrazu = kopia wypalona.
- PES dalej wyśrodkowany (`d.center()`) — maszyna i tak centruje wzór w tamborku.
- Waluta: `settings.ui.currency` (domyślnie EUR), cena w panelu Cennik, karta haftu po angielsku z ceną z interfejsu.

## Sesja: font interfejsu + plan dalej (2026-11-29)
- Font interfejsu: `src/lib/fonts.js` (fontsource-variable: Space Grotesk — domyślny (wybór użytkownika, OFL 1.1); Inter, JetBrains Mono, Space Grotesk, Manrope, Geist, Segoe UI). Wybór w Ustawieniach → „Font interfejsu” (podgląd każdego, działa od razu), zapis w localStorage `font`.
- Jutro najpierw: usunąć pozostałe fonty (zostaje tylko Space Grotesk): `npm uninstall` 6 pakietów fontsource, `fonts.js` → sam import Space Grotesk, wybór fontu z Ustawień do usunięcia.
- Do zrobienia — technologia zostaje (Tauri + Rust + Svelte), robimy propozycje porządkowe w tej kolejności:
  1. Rozbić `App.svelte` (~1800 linii) na komponenty: pasek narzędzi, warstwy/outliner, panele właściwości, okna (ustawienia, zapis), paleta.
  2. TypeScript w froncie (typy zgodne z Rustem).
  3. Silnik haftu jako osobny crate (biblioteka) — testy na prawdziwych PES, ewentualnie CLI.
  4. WebGL/WebGPU do rysowania ściegów — dopiero gdy wolno przy dużych wzorach.
  5. Przed wydaniem: bundler Tauri, podpisywanie, updater; licencje (Ink/Stitch GPL → tylko czytamy fonty z instalacji, bez kopiowania kodu).
- Potem: import czcionek Ink/Stitch (plan wyżej), czcionki jednokreskowe (Hershey), kreator czcionek (auto-satyna z fontu systemowego, edycja litera po literze, zapis w formacie Ink/Stitch), funkcje z Ink/Stitch (symulator, auto-route, fill/stroke→satyna, ties/trims, napis po ścieżce).

## Sesja 2026-12-12: przegląd konkurencji + braki
- Punkty 1–3 planu wyżej zrobione wcześniej (komponenty, TypeScript, crate `stitch-engine`).
- Podkład na obiekt: `StitchOpts` (underlay auto/none/light/medium/heavy, spacing, pull_comp) w panelu Obiekt; `.nui` pole `opts`.
- Symulator szycia: Spacja = start/pauza, pasek `SimBar.svelte` (suwak, ⏮/⏭ po kolorach, prędkość).
- Odczyt PES/DST: `formats::read_machine`; otwarcie = nowy projekt z warstwą, upuszczenie na projekt = nowa warstwa. Obiekt `Geom::Stitches` / `Kind::Stitches` (przesuwanie, nić, kolejność; bez obrotu/skali). CLI `--read plik.pes podgląd.png`.
- Zdjęcia: filtr bilateralny (Lab) zamiast rozmycia — faktura znika, kontury zostają; filtr większościowy o połowę mniejszy. CLI: `HAFT_DETAIL=1.0`.
- Materiały: podpowiedź flizeliny przy presecie, nowy preset Ręcznik.
- Ściegi wiążące już były (`PathBuilder::lock`).
- Do sprawdzenia: wszystko powyższe w programie i na maszynie (Doom: `Downloads/doom_90mm.pes`).
- Zdjęcie → haft: obiekty z obrazu dostają rodzaj Auto. Wąskie części (kontury, paski ≤ 7 mm) idą satyną, szerokie plamy tatami (`regions::split_thick`). Naprawione pętle satyny po szkielecie: ślad pomijał piksele na schodkach, każdy z nich startował nową pętlę, a końce łączyła cięciwa, co dawało wachlarze. Szerokość przy rozwidleniach jest ograniczona do mediany gałęzi.
- Kontrola wzoru (`engine/src/checks.rs`, zakładka Wynik): za szeroka satyna (> 8 mm), za wąskie wypełnienie (< 1,5 mm), za mały napis (< 5 mm), dużo krótkich ściegów (< 0,3 mm), wzór poza tamborkiem. Kliknięcie ostrzeżenia zaznacza obiekt. Pomysł z ZigZag.
- Wczytane ściegi PES/DST: obrót 90°, lustro X/Y, obrót o kąt i skala w % (panel Obiekt, komenda `transform_stitches`). Skala nie dodaje ściegów.
- Obraz jako podkład (zakładka Obraz → „Tylko podkład do rysowania”): `Params.image_ref`, segmentacja zwraca pustą listę, a obraz rysuje się pod haftem w rozmiarze i miejscu wzoru z kryciem 5–100 % (krycie zapisywane w ui projektu). Różdżka, lasso i gumka są wtedy wyłączone. Ukrycie warstwy Oryginał chowa podkład.
- Aplikacja (`Kind::Applique`, dla obszarów i zamkniętych kształtów): linia położenia (2,5 mm) → stop → przyszycie (1,5 mm) → stop → satyna 3 mm na brzegu. Stop to kolejny blok z tą samą nicią, a lista nici pokazuje go jako „stop, ta sama nić”.
- Domyślny min. detal przy konwersji zdjęcia: 1,0 mm (był 1,5 mm i gubił cienkie kontury).
- Do zrobienia: kolory nici z nagłówka PES v5/v6 (teraz kolory są tylko z palety PEC). Potrzebny prawdziwy plik z innego programu do sprawdzenia offsetów.

### Sesja 2026-12-12 (samodzielna, ~2 h): jakość zdjęcie → haft
Mierzone CLI `nuitori --photo` (wypisuje stitches/trims/colors; HAFT_DBG=1 daje obcięcia per kolor) na własnej grafice testowej (sowa, buźka).
- **Satyny po szkielecie szyły się wielokrotnie.** Na schodkach szkieletu piksele w środku linii były brane za „końce” i ślady dublowały się. Teraz każdy piksel szkieletu należy do jednej kolumny. Sowa: 56 tys. → 14,8 tys. ściegów, 99 → 35 min. Dotyczyło każdej konwersji zdjęcia (też Dooma) i satyn Auto z SVG. Test `ring_satin_is_sewn_once`.
- Kolejność kolorów: grube plamy najpierw, kontury na wierzchu (`photo::sew_order`), z zakładką 0,4 mm pod kolor szyty później (`photo::underlap`), więc bez szpar na styku.
- Końce kolumn w rozwidleniach zachodzą na sąsiednią kolumnę, więc w miejscach styku nie ma klinów gołego materiału.
- Mapa pokrycia (`fill::Cover`, siatka 0,5 mm): przejście, które w całości leży pod obiektem szytym później, idzie ściegiem zamiast obcięcia. Przejście po własnym, już wyszytym wypełnieniu było widoczne, więc zostało wyłączone.
- Sieć satyn (`regions::order_columns`): boczne gałęzie „tam i z powrotem” (przejście po osi, potem satyna wraca), więc mniej obcięć w konturach.
- Tatami: przejście wzdłuż brzegu, gdy całą drogę coś zakryje (`edge_route`).
- Plamy koloru węższe niż 0,5 mm (rozmyty brzeg) są wchłaniane przez sąsiada.
- Obcięcia: sowa 97 → 86, buźka 55 → 49. Najwięcej zostaje w dużych wypełnieniach z dziurami: przejście między kawałkami tego samego koloru po wierzchu tego koloru byłoby widoczne.
- Do zbadania: w logo z próbek (`samples/przyklad_logo.svg`) między literami F i T (oraz H i A) widać krótką nitkę po gołym materiale (~2–3 mm). To nie jest przejście przez `PathBuilder::go`, bo próba obcinania krótkich odsłoniętych przejść niczego nie zmieniła i została cofnięta. Trzeba zrzucić punkty wokół tego miejsca i znaleźć, co je stawia.

## Sesja 2026-12-13: edytor jak Illustrator/Blender
- Obrazy (JPG/PNG) to obiekty w warstwach (`RefImage` w projekcie, `refs`): przesuwanie, obrót, skala, krycie, blokada, „Nad haftem”; ustawienia w panelu N.
- „Konwertuj na haft…” (jak Image Trace): obraz chwilowo źródłem, ustawienia w zakładce Obraz, Zastosuj = nowa warstwa (`trace_ref` / `end_trace`). Warstwa Oryginał tylko dla SVG / starych projektów.
- Pióro (Shift+6): róg / łuk, zamknięcie = wypełnienie; na kształcie: + dodaj punkt, − usuń, ↗ kontynuuj linię. Ctrl+Z cofa punkt w trakcie rysowania.
- Bryły: prostokąt, elipsa, wielokąt, gwiazda — parametry edytowalne po narysowaniu (panel N).
- Operacje logiczne (polygon-clipping) w panelu N, zakładka Logiczne; zaznaczanie wielu (Shift, ramka, A), G/R/S grupy.
- Przyciąganie jak w Blenderze (menu na środku nagłówka), też na zablokowanej osi; Obrysy (wireframe) jako przełącznik widoku.
- Blokada i krycie obiektów, przeciąganie oczek/kłódek po liście.
- Zamknięty kształt szyty po ścieżce (satyna / ścieg prosty), początek pętli (`opts.start`), auto-szew omija narożniki.
- Rygle wzdłuż ściegu (nie ukośnie — usunięte „ogonki”).
- Pola w panelu N na żywo; Ustawienia → Wydajność → lżejszy podgląd.
- Do sprawdzenia: przyciąganie (użytkownik zgłaszał błędy — poprawione krawędzie i oś).
- G/R/S (grupa, cały obiekt, pola N) na żywo: obiekt znika ze starego miejsca, ściegi rysowane w nowym; po zatwierdzeniu podgląd trzyma się do przyjścia nowych ściegów. „Lżejszy podgląd” = stary tryb (kształt nad starym wzorem).
- Panel obiektu zwarty: liczba ściegów i pióro (Edit Mode) w nagłówku, nić + ścieg w jednym wierszu, pomoc pod ⓘ. Krycie nad listą warstw (jak Affinity).
- „Potem edycja punktów” na pasku narzędzi rysowania. Symulator naprawiony (cache tła nie znał pozycji symulatora).
- Import PES v5/v6: prawdziwe nici z nagłówka (RGB, numer, nazwa) zamiast palety PEC; test `pes_v6_real_threads` (plik z pyembroidery).
- Przyciąganie: edytowany obiekt nie jest już celem w Edit Mode (punkt przyklejał się do starego miejsca / ślizgał po starym obrysie); rogi obrazów podkładu są celami przy G; cache geometrii po treści punktów.
- SVG otwierany = nowy projekt z edytowalnymi kształtami (`vector::import`): krzywe Béziera 1:1 (Tab działa), `<g>` najwyższego poziomu → warstwy (nazwa = id), `<image>` → obiekty-obrazy (też pliki względne), obrys ≥ 1,2 mm → satyna, cieńszy → ścieg prosty. Upuszczony na projekt → `import_svg` (nowe warstwy). Stare projekty z SVG jako Oryginał działają po staremu. Uwaga: zakryte części nie są wycinane (jak przy rysowaniu) — w razie potrzeby operacje logiczne.
- Warstwy: Ctrl+klik = dodaj/odejmij, Shift+klik = zakres. Zmiany w panelu Obiekt (nić, ścieg, kąt, podkład, odstęp, kompensacja, krycie) idą na wszystkie zaznaczone (`edit_object` z `more`).
- Zgodność ze ściągą „Digitizing 101”: wypełnienie 4 mm we wszystkich presetach, preset ustawia poziom podkładu (`Params.underlay_level`), nowy preset Skóra / winyl (0,6 mm, lekki podkład), push comp 0,2 mm na otwartych końcach satyny (`satin_var`), kontrola krótkich ściegów od 0,5 mm. Domyślnie pull comp 0,25, podkład średni.
- Poprawka: edycja wielu obiektów gubiła zaznaczenie po pierwszej odpowiedzi silnika (efekt na `out` zamiast liczby obiektów).

## Sesja 2026-12-15: test na maszynie (doom, koszulka 280 g, cutaway 80 g)
Haft finalny wyszedł „znacznie lepiej”. Co poprawiło:
- **Domyślne jak Ink/Stitch:** odstęp rzędów 0,25 mm (było 0,45 → prześwity), ścieg 3 mm, pull comp 0, podkład co 3× odstęp prostopadle (było co 2 mm). Presety materiałów: 0,25 (ręcznik 0,22, skóra 0,4). Pole odstępu od 0,2.
- **Przejścia wzdłuż krawędzi** zamiast obcięć wewnątrz kształtu (jak „underpath”): obcięcia 221 → 161.
- **Tatami od skrajnego rzędu**, wężyk trzyma kierunek: koniec z szyciem „na dwa razy od połowy” (test `tatami_entered_mid_shape_is_sewn_in_one_pass`).
- **Zakładka 0,4 mm** (`UNDERLAP` w objects.rs): wypełnienie wchodzi pod sąsiada szytego później — koniec szczelin między kolorami (test `butted_fills_underlap_only_under_the_later_one`).
- Poprawki w samym `doom.nui` (nie w kodzie): pull comp 0,3 na dzianinę, białe obwódki oczu (satyna 0,5 mm) z pull comp 0, usunięty duplikat Fill 17 (kopia Fill 14) i 4 drobinki < 2 mm².

### Pomysł: narzędzie „Popraw projekt” (do zrobienia)
Automat, który robi to, co tu ręcznie skryptami w Pythonie:
- duplikaty obiektów (ta sama maska/kształt, ten sam kolor) → usuń;
- drobinki wypełnień < ~2 mm² → usuń albo dołącz do sąsiada (każda = rygle + obcięcie + puchate końcówki);
- satyny < ~0,7 mm: kompensacja proporcjonalna do szerokości (wąska kolumna mniej ściąga; teraz 0,5 mm rośnie do ~1 mm) albo zamiana na potrójny ścieg prosty;
- odstęp rzędów z ustawień materiału zamiast własnych nadpisań obiektów (np. stare 0,4);
- zakryte części wypełnień (czarny tło w doom w 54 % pod zielonym) → opcjonalne wycinanie z zakładką;
- raport: wkłucia, obcięcia, gęste miejsca (> 3 warstwy), ściegi < 0,3 mm, ostrzeżenie o flizelinie dla dzianiny.
Forma: przycisk w panelu kontroli projektu (checks.rs już ma część ostrzeżeń) z listą „Napraw” / „Napraw wszystko”, każdą zmianę da się cofnąć (Ctrl+Z).

## Sesja 2026-12-17: „Popraw projekt”
- Panel „Popraw projekt” w zakładce Kontrola (fixes.rs, komendy `fix_plan` / `fix_design`): duplikaty, drobinki < 2 mm², kompensacja 0 na satynach < 0,7 mm, własny odstęp rzadszy niż materiał, zakryte części wypełnień. Liczone na bieżąco (~0,1 s na doom), „Napraw” per grupa i „Napraw wszystko” = jeden krok Ctrl+Z. Warstwa Oryginał pomijana.
- Na kopii doom sprzed poprawek znajduje to samo, co poprawiane ręcznie (Fill 17 = kopia Fill 14, drobinki, cienkie satyny).
- Zakryte części: wycinane tylko, gdy obiekt szyty sam ma ≥ 5 % mniej ściegów i nie więcej obcięć. W doom tło po wycięciu: tyle samo ściegów, obcięcia 3 → 18 (tatami z dziurami dzieli rzędy) — więc nie proponuje. Do zrobienia: tatami lepiej omijające dziury (wtedy wycinanie zacznie się opłacać).
- **Błąd naprawiony:** `Mask::grown` przesuwał wynik o promień w prawo/dół → zakładka 0,4 mm była 0,8 mm z prawej/dołu i 0 z lewej/góry. Teraz symetryczna (test `grown_is_centered`).
- **Fale wokół doom (18.12):** porównanie z kupionym wzorem Oni (Wilcom): nici na mm² tyle samo, ale doom ma 6,1 ściegu/mm² wobec 3,0 — średni ścieg 1,6 mm wobec 2,9 (Oni: tatami 4,0 mm, doom 3,0; doom 17 % ściegów < 0,5 mm, Oni 7 %). Więcej wkłuć = dziurawienie i ściąganie dzianiny. Presety zmienione na wartości komercyjne: tatami 0,40 mm (Hatch: na dzianinie < 0,35 = „tektura”), ścieg 4 mm, pull comp wg tabeli Wilcom (koszulka 0,35, polar 0,40, bawełna 0,20). Domyślne parametry = preset Koszulka. Narzędzie: test `density_probe` (FILES=…) w fixes.rs. Do zbadania: skąd 5 tys. ściegów < 0,5 mm w doom (cienkie satyny obrysów? końce rzędów?).
- Zmiana „wypełnienie pod obrysami” (161ee2a) cofnięta: na zdjęciach zieleń wychodziła ZA obrys (nie prześwit) — to był błąd `grown` (zakładka 0,8 mm w prawo/dół).

## Sesja 2026-12-22: gęstość (błędna jednostka w 0.6.0), nowy podgląd, błędy
- **Jednostka odstępu rzędów.** Wilcom / Hatch / Bernina mierzą między rzędami w tę samą stronę (co drugi rząd), Nuitori i Ink/Stitch między sąsiednimi. Ich 0,40 mm = tutaj 0,20 mm. Zmiana z 18.12 (0,40 w presetach, wydana w 0.6.0) szyła wypełnienia o połowę za rzadko. Zmierzone pliki komercyjne: 0,17–0,28 między sąsiednimi rzędami.
- Presety: koszulka 0,22, polar/polo 0,20, bawełna 0,20, ręcznik 0,18, skóra 0,25; ścieg 4 mm i pull comp bez zmian. Panel Ściegi ostrzega, gdy projekt ma odstęp > 1,35 × standard materiału (stare projekty), z przyciskiem „Ustaw standard”. Próbnik: rząd 1 = 0,18–0,30.
- Tatami: rząd zawraca na wspólnym wkłuciu (bez łącznika 0,2–0,4 mm), igły przesunięte co 1/4 ściegu (4 rzędy), podkład 1,5 mm / ścieg 4 mm, od 100 mm² też ścieg po brzegu. Doom: ściegi < 0,5 mm 17 % → 7 % (Oni 7 %).
- Rygiel wejściowy: wypełnienie po obcięciu go nie dostawało (ścieg w miejscu zużywał flagę). Test `fill_after_trim_is_locked_and_has_no_zero_stitches`.
- Widok realistyczny od nowa (realistic.ts, WebGL2): nić z wysokością, bufor głębi, cienie z mapy wysokości, połysk, skręt; działa też w symulatorze. Bez WebGL2 zwykłe ściegi. `out` w App.svelte jest surowy, reaktywne są tylko `out.objects`.
- Inne błędy: uszkodzony plik kasował otwarty projekt; F5 tuż po zmianie eksportował stary wzór; nazwa eksportu z obrazu zamiast z projektu; licznik ST w DST bez skoków obcięcia; ostrzeżenie o tamborku liczyło obraz, nie haft.
- Przeciąganie pól liczbowych: odpowiedź backendu na wartość pośrednią nadpisywała nowszą i taka się zapisywała. Zmiany czekające w kolejce (`now` w `enqueue`) wracają teraz po każdej odpowiedzi.
- Testy okna: 4 „stare błędy” (`outliner`, `photo`, `polish`, `rotscale`) sprawdzały dawne zachowanie programu; poprawione 23.12, cały zestaw przechodzi.
- 0.6.1: obrót napisu czcionką haftu z panelu N ginął (pole wysyła zmianę 2×, `set_vector` brał kąt z interfejsu zamiast z obiektu) — poprawione. Testy można puszczać równolegle: osobne `NUI_PORT` i `TEMP`.
- Plik maszyny otwarty i wyeksportowany ponownie: wszystkie wkłucia oryginału zostają, dochodzi ok. 1 % ściegów zabezpieczających przy obcięciach (Kunai LG 28 484 → 28 758).

### Stan na koniec sesji 22.12 i od czego zacząć
- Wszystko powyżej jest **niezacommitowane** na `nuitori-editor`; build testowy gotowy (`src-tauri/target/release/nuitori.exe`). Czeka decyzja: commit + wydanie 0.6.1 (0.6.0 ma presety o połowę za rzadkie).
- Nowy renderer zaakceptowany („wygląda o wiele lepiej”).
- Próbnik do uszycia: `probnik-v2.pes` na pulpicie (kopia w `out/`, 87 × 59 mm, ok. 13 min, 3 kolory). Stary `Desktop/Haft/probnik.pes` nieaktualny.
- Jak czytać próbnik (kolumny 1–5 od lewej, tyle kresek pod spodem):
  - rząd 1, odstęp rzędów: 0,18 / 0,20 / 0,22 / 0,25 / 0,30 mm → najrzadszy, który jeszcze kryje i nie jest sztywny;
  - rząd 2, kompensacja: 0 / 0,2 / 0,35 / 0,5 / 0,7 mm → ten, gdzie zieleń dochodzi do czarnego obrysu bez szpary i nie wychodzi za niego;
  - rząd 3, szerokość satyny: 0,6 / 1,0 / 1,5 / 2,5 / 4,0 mm → od której wygląda czysto.
- Do zapytania: wynik próbnika (najlepiej zdjęcie) i jak wyszły hafty z weekendu 19–20.12.

### Wynik próbnika (probnik-v2, uszyty 22.12)
Cienka czarna koszulka, cutaway 80 g + cieńsza tearaway pod spodem, nici zielona i szara. Zdjęcia: `test/`. Ocena użytkownika + pomiar ze zdjęcia wyprostowanego do mm (jedna próba, dokładność ok. 0,2 mm). Skala sprawdzona linijką po wyjęciu z tamborka: rząd obrysów 86,5 mm, w pliku 86,8.
- Gęstość: 0,18 i 0,20 kryją i nie są sztywne, 0,22 lekko prześwituje, 0,25–0,30 wyraźnie. **Koszulka 0,22 → 0,20** (= standard 0,40 Wilcoma).
- Kompensacja: przy obrysie 0,8 mm bez kompensacji 0 i 0,2 zostawiają szparę po bokach, 0,35 minimalną, 0,7 pasuje najlepiej, ale przy 0,5 i 0,7 wystaje podkład satyny. Zostaje 0,35 (w projekcie obrys na wypełnieniu dostaje jeszcze 0,21 na stronę).
- Pchanie: wypełnienie wychodzi ok. 0,9 mm za brzeg po stronie, od której zaczyna się szycie (ok. 0,4 mm poza obrys), we wszystkich 5 kwadratach; po stronie końca równo. Pasuje do tego też romb w rzędzie 1 (rzędy 45°; kwadrat 1 ma przekątne 18 i 20 mm linijką). **Zrobione:** `push_comp` — brzeg startu wypełnień cofnięty o 0,6 mm na koszulce i bluzie (pełne od 12 mm wysokości, niżej proporcjonalnie; reszta materiałów 0, bo niezmierzona). Pole „Cofnięcie startu” w panelu Ściegi. Stare projekty mają 0 — trzeba ponownie wybrać materiał. Doom / kotek / badge: zero nowych dziur, obcięcia 169 → 173, 79 → 85, 13 → 13. Niesprawdzone na maszynie: `out/probnik-mini.pes` (`--sampler-mini`: 2 kwadraty z obrysem + satyna 4 mm, 43 × 15 mm, ok. 4 min; kopia na pulpicie, użytkownik doszywa obok probnik-v2) albo pełny `out/probnik-v3.pes` (tu kwadraty 1, 3, 5 rzędu 2 startują od góry, a 2 i 4 od dołu).
- Satyna bez kompensacji: 4,0 → 3 mm (linijka), 2,5 → 1,6–1,9, 1,5 → 0,9–1,0, 1,0 → ok. 0,8 (zdjęcie), czyli do ok. 0,5 mm na stronę przy 4 mm. Preset 0,35 na stronę wystarcza do ok. 2,5–3 mm, przy 4 mm brakuje łącznie ok. 0,3 mm. Zostaje bez zmian; kompensacja zależna od szerokości dopiero, gdy szerokie satyny wyjdą za wąskie w prawdziwym projekcie.
- Supły pod obrysami: **naprawione** (`SEAM_LEAD` w fill.rs; najgęstsze miejsce 14–16 → 10 wkłuć w promieniu 0,5 mm, szew dalej od narożnika). Niesprawdzone na maszynie.

- **Mały próbnik (probnik-mini) uszyty 22.12**, obok starego, obrócony o 90°, obrys złotą nicią: zieleń nie wychodzi za obrys z żadnej strony i nie ma szpar (poza drobną kropką zielonej nici przy lewym dolnym rogu kwadratu 1, zapewne rygiel końcowy). Obrysy 15,0 × 15,0 mm (w pliku 15,2). Satyna 4 mm wyszła ok. 4,1 mm, ale szyta wzdłuż dzianiny, a nie w poprzek jak poprzednio, więc porównanie z 3 mm niepełne. Supły od spodu (zdjęcie): najgorsze zgrubienie przy starym obrysie ok. 3 × 2 mm, przy nowym kwadracie 2 ok. 1 × 1,5 mm; przy kwadracie 1 tylko postrzępiony koniec złotej nici w miejscu, gdzie zaczyna się ten kolor.
- Linijka na małym próbniku: satyna minimalnie ponad 4 mm, obrysy 1 mm (narysowane 0,8, szyte 1,22). Użytkownik: supły OK; spod satyny i kwadratu z rzędami wzdłuż dzianiny minimalnie widać czarny materiał. Zostaje 0,20 (standard, Kunai tak samo); na ciemny materiał z jasną nicią 0,18. Gęstość satyny jest stała (`SATIN_SPACING` 0,2), nie ma jej w panelu.
- Wzorzec komercyjny: kupiony „Naruto Kunai” (Bernina, `Desktop/Haft/Naruto kunai`, tylko do testów). We wszystkich 3 rozmiarach tatami 0,20 mm między sąsiednimi rzędami, satyna co drugi ścieg 0,40 mm, ścieg tatami do 4 mm — dokładnie nasze ustawienia. LG 84 × 198 mm, 28 448 ściegów, 4,2/mm²; MED 6,3/mm²; SM 11/mm² (za gęsty na dzianinę).

### Plan po 0.6.1 (ustalony 22.12): łączenie konturów → nowe wypełnienia → przebudowa UI w stylu Blendera
- Gęstość satyny: zrobione (po 0.6.1): „Odstęp satyny” w materiale i na obiekcie, `satin_spacing` 0,12–0,5 mm, domyślnie 0,20 = 0,40 w Wilcomie, wynik domyślny bez zmian; test okna `satin.mjs`. Bez trybu „auto wg szerokości”: kupione pliki (Kunai, Oni) mają stałe 0,38–0,40 mm przy 1–7 mm szerokości, Samurai 0,30–0,32.
- Łączenie konturów: zrobione 22.12 (niezacommitowane). `route.rs` = najtańsza droga (Dijkstra/A*, siatka 0,3 mm, do 40 mm) wnętrzem obiektu, pod późniejszymi obiektami i satynami (`Cover`, ciemna nić nie idzie pod dużo jaśniejszą) i dookoła dziur w tatami; goły materiał najwyżej 1,5 mm (`MAX_BARE`), także przy przejściu do nowego obiektu (`PathBuilder.fresh`; dawniej 3 mm widocznej nici). Otwarte linie szyte od bliższego końca (`flip`), „Mniej zmian nici i obcięć” wybiera najbliższy obiekt i nigdy nie zwiększa liczby zmian nici. Obcięcia: doom 176 → 154 (z przyciskiem 137), kotek 74 → 64 (52), doom-test 81 → 79 (72), badge 13. Sprawdzone i odrzucone: przejście po poprzednim kształcie tej samej nici (zysk 1–3 obcięcia). Pomiar: test `trim_probe` w `fixes.rs`, testy okna `optimize.mjs`.
- Wypełnienia: zrobione 22.12 (niezacommitowane). Faktura (`Pattern`: gładka, cegiełki, jodełka, fale, romby), wygięcie rzędów (`bend` −100..100 %, `waves`, układ `Frame` w `tatami`; ścieg skracany do krzywizny) i rodzaj „Wzorki” (`motif.rs`: łuski, romby, fale, serca, gwiazdy + cienki obrys). Nieszyte jeszcze na maszynie. Test okna `fills.mjs`, podgląd wszystkich: test `fill_showcase`.
- Szablon 1:1 (Plik → PDF, `template.rs`): krzyżyk w środku wzoru (= środek w pliku maszyny), ramka do wycięcia, strzałka góry, kreska kontrolna 50 mm; A4 pion/poziom, większe wzory na kilku kartkach. Nie wydrukowany jeszcze na prawdziwej drukarce.
- Autozapis (22.12, niezacommitowane): co minutę kopia niezapisanego projektu w `%APPDATA%/nuitori/recovery/<pid>.nui`, blokada `<pid>.lock` (kilka uruchomień naraz nie widzi swoich kopii); po awarii okno „Odzyskiwanie projektu”. Test `recovery.mjs` zabija proces naprawdę.
- Eksport realistycznego PNG (z kolorem materiału i bez tła, do 4000 px) z renderera WebGL; bez WebGL2 rysuje silnik po staremu. Test `exports.mjs` zapisuje PNG, PDF szablonu i PES do plików.
- Kontur: odnogi szyte po kolei i przejścia wewnątrz kształtu (`travel` w `regions.rs`): 7051 → 660 obcięć na 292 losowych kształtach, krycie bez strat; szpary łatane na małej masce (5,1 → 0,3 s przy 90 × 75 mm).
- Testy losowe `fuzz.rs` (60 projektów przy każdym `cargo test`, dłużej: `fuzz_long`, jeden przypadek: `fuzz_one`, krycie i obcięcia każdego wypełnienia: `fill_cover`). Znalazły: kształt za mały na ścieg zostawiał w pliku pusty kolor (maszyna prosiła o nić bez powodu) — naprawione w `drop_idle`.
- Konwersja zdjęcia: podgląd liczy ściegi na cały kolor, po „Zastosuj” każdy kształt ma własny ścieg, więc liczba ściegów i cena się zmieniają (próbka: 41 403 → 32 337). Podgląd mógłby liczyć tak samo.
- Import SVG z wieloma warstwami daje bardzo dużo zmian nici (`pawciodrums.svg` 70, `drums.svg` 37) — podpowiadać „Mniej zmian nici” zaraz po imporcie?
- UI, drugie podejście (22.12): makiety A/B/C odrzucone („wyglądają jak soft, co nic nie robi”). Zostaje gęsty układ jak w Blenderze; przyjęte dwie rzeczy: ikony narzędzi w jednym pływającym pasku (`toolIcons.ts`, 22 px: płaskie, jasnoszare z jednym stonowanym kolorem; wersja z cieniami odrzucona jako „za bardzo 3d, clipart”; zakładki po prawej jednobarwne 16 px) oraz wybór ściegu, faktury i wzorka z obrazków (`Tiles.svelte`, `swatches.ts`).
- PES kupionych wzorów (v0100) ma w nagłówku wpisaną ramę projektanta: Kunai MED 54 × 127 mm ma „160 x 260” i NV880E odrzucała ramę 150 × 150, a kolory pokazywała jako same białe. Obejście: ten sam blok PEC z prostym nagłówkiem PES0001, bez ramy (Design Database Transfer pokazuje go z dobrymi kolorami; na maszynie jeszcze niepotwierdzone). Sam nowy nagłówek nie wystarczy: po miniaturach PEC jest ogon nowszej wersji i z nim Design Database Transfer pomija plik.
- Kunai MED uszyty na koszulce (22.12): kolory i kształt dobre (szer./wys. ze zdjęć 0,44–0,45, w pliku 0,455), ale materiał wokół się pofalował. Wzór ma ok. 6 wkłuć/mm², 3 razy więcej niż próbniki. Rama 150 × 150, flizelina wycinana 80 g, materiał napięty, nie naciągnięty; falował już w trakcie szycia i przez to miejscami rozjechały się ściegi. Klej tymczasowy i 600 ściegów/min też były, więc przyczyna to najpewniej sam wzór na jednej warstwie: 57 % powierzchni ma 2+ kolory na sobie, 20 % 3+, a 59 % nici idzie poziomo (pionowo 14 %), czyli wzdłuż rozciągania dzianiny. Próbniki na 80 g + odrywanej leżały płasko. Fastrygi w pliku nie ma, pierwszy przebieg (404 wkłucia) to kontur po krawędzi wzoru. Naprężenie: na spodzie satyny 4 mm dolna nić zajmuje ok. 50 % (cel 1/3), czyli górna jest lekko za mocna. Zalecenie: druga warstwa, fastryga z maszyny, naprężenie górnej lekko mniej (było 2,4 na wszystkim). Pomysł: podpowiedź flizeliny zależna od gęstości wzoru, nie tylko od materiału.
- Fastryga (23.12): „Fastryga dookoła wzoru” w zakładce Materiał, domyślnie wyłączona. Prostokąt 5 mm od wzoru, ściegi do 5 mm, pierwsza nić, bez zabezpieczeń, potem obcięcie (`Design::basted`); tylko w plikach maszyny, nie w PNG i szablonie. W ciasnym tamborku bliżej wzoru, poniżej 2 mm pominięta z ostrzeżeniem. Stan w `ui.baste` projektu. Testy: `basting_box`, `baste.mjs`. Jeszcze nieszyta.
- Akcent programu to czerwień z logo (`--accent` #b83232, logo #c83030) zamiast niebieskiego Blendera, ale tylko na narzędziach, widokach, zakładkach i głównych przyciskach; właściwości, suwaki, kafelki i zaznaczone wiersze są szare (decyzja użytkownika).
- NV880E ma w zestawie ramki 100 × 100, 150 × 150 i 160 × 260 (nie 130 × 180); 150 × 150 dodane na liście Brothera, listy tamborków układa `hoopsFor()`.
- UI przebudowane według makiety (22.12): podpisane zakładki, materiał / tamborek / rozmiar haftu zawsze w nagłówku widoku (`SetupChips.svelte`; w pasku narzędzia nie mieściły się przy Tekście), trudne pola pod „Zaawansowane” (stan pamiętany w `ui.advanced`, napis „własne wartości”, gdy obiekt ma coś zmienione). „Szerokość oryginału” tylko dla projektu z obrazem. Test `layout.mjs`; inne testy startują z rozwiniętym „Zaawansowane”.
- „Wyślij do maszyny (Wi-Fi)”: PES do `Dokumenty/Nuitori` i start Design Database Transfer (`EmbDBT.exe`), jeśli jest zainstalowany; program Brothera nie ma opisanego sposobu przyjęcia pliku, folder wybiera się w nim ręcznie.
- Kolory Polyneon: 6 odcieni różni się od karty Madeiry (1678, 1971, 1670, 1801, 1938, 1866); decyzja użytkownika 22.12: paleta zostaje bez zmian.
- UI: podpisane zakładki, materiał i tamborek zawsze widoczne, „Szerokość 90 mm” przy wzorze 49 mm (mylące), jedna jednostka gęstości (0,40 jak w innych programach?).
- Kunai: w PES zapisana nazwa źródła „.EMB” = Wilcom (EmbroideryStudio albo Hatch); MED i SM to pomniejszony LG (te same odcinki), dlatego SM jest za gęsty.

### Pomysły na funkcje (kolejność = polecana)
1. Autozapis: zrobiony.
2. Realistyczny PNG: zrobiony.
3. Wycinanie zakrytych części wypełnień (tatami omija już dziury bez obcięć).
4. Eksport VP3 (Husqvarna / Pfaff).
5. Rozpoznawanie satyny / wypełnień wprost z pliku ściegów (dziś przez obraz).
6. Import SVG: clipPath i zagnieżdżone grupy.
7. Dziurki na guziki.
Niesprawdzone jeszcze pod kątem błędów: konwersja zdjęć (photo.rs), część api.rs.
