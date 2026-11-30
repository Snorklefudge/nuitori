// Tłumaczenia interfejsu. Teksty w kodzie są po polsku (klucze), domyślny język to angielski.
// Zmiana języka działa po ponownym uruchomieniu (stałe listy akcji i etykiet liczone są raz).
// Teksty z backendu (nazwy obiektów, kroki cofania) przychodzą po angielsku — `tb` tłumaczy je na polski.

export const LANGS = [["en", "English"], ["pl", "Polski"]];
export const lang = localStorage.getItem("lang") ?? "en";
export const setLang = (l) => localStorage.setItem("lang", l);
export const locale = lang === "pl" ? "pl" : "en";

const fill = (s, a) => (a.length ? s.replace(/\{(\d)\}/g, (_, i) => a[i]) : s);

/// Tekst interfejsu (klucz po polsku); {0}, {1}… = argumenty.
export function t(s: string, ...a: unknown[]) {
  return fill(lang === "en" ? (EN[s] ?? s) : s, a);
}

/// Tekst z backendu (po angielsku) → bieżący język.
export function tb(s: string) {
  if (lang === "en" || !s) return s;
  if (PL_BACK[s]) return PL_BACK[s];
  for (const [re, r] of PL_BACK_RE) if (re.test(s)) return s.replace(re, r);
  return s;
}

const PL_BACK: Record<string, string> = {
  Settings: "Ustawienia", "Object change": "Zmiana obiektu", "Edit points": "Edycja punktów", Visibility: "Widoczność",
  "Delete object": "Usunięcie obiektu", Order: "Kolejność", "New layer": "Nowa warstwa", "Delete layer": "Usunięcie warstwy",
  "Layer order": "Kolejność warstw", "Layer visibility": "Widoczność warstwy", "Layer name": "Nazwa warstwy",
  "New object": "Nowy obiekt", Duplicate: "Duplikat", Move: "Przesunięcie", Selection: "Zaznaczenie", "Edit image": "Edycja obrazu",
  "Bake image": "Wypalenie obrazu", Paste: "Wklejenie", "Edit text": "Edycja tekstu", Original: "Oryginał", Baked: "Wypalone",
};
const PL_BACK_RE: [RegExp, string][] = [
  [/^Layer (\d+)$/, "Warstwa $1"], [/^Running (\d+)/, "Ścieg prosty $1"], [/^Satin (\d+)/, "Satyna $1"],
  [/^Rail satin (\d+)/, "Satyna szynowa $1"], [/^Fill (\d+)/, "Wypełnienie $1"], [/^Text /, "Tekst "], [/^Color (\d+)/, "Kolor $1"],
  [/^Shape (\d+)/, "Kształt $1"], [/^Line (\d+)/, "Linia $1"], [/ copy$/, " kopia"],
];

const EN = {
  "G / R / S — przesuń, obróć, skaluj": "G / R / S — move, rotate, scale",
  "Dodano napis — tekst, czcionkę i wysokość zmienisz w panelu Obiekt · G R S przesuwa, obraca, skaluje": "Text added — change text, font and height in the Object panel · G R S move, rotate, scale",
  Pomoc: "Help", "Zgłoś problem…": "Report a problem…", "Strona projektu": "Project website", Widok: "View", Element: "Item",
  "Pasek narzędzi": "Toolbar", "Panel boczny": "Sidebar", "Położenie": "Location", Wymiary: "Dimensions", "Nic nie zaznaczono": "Nothing selected",
  Nakładki: "Overlays", Wzór: "Design",
  Transformacja: "Transform", Obrót: "Rotation",
  "Przywróć domyślną wartość": "Reset to Default Value", "Przywróć wszystkie w grupie": "Reset All to Default Values",
  "Kopiuj wartość": "Copy Value", "Wklej wartość": "Paste Value", "Wyczyść położenie (środek tamborka)": "Clear location (hoop center)",
  "Wyczyść obrót": "Clear Rotation", Lustro: "Mirror", Zastosuj: "Apply", "Lustro X (lokalnie)": "X Local", "Lustro Y (lokalnie)": "Y Local",
  "Obrót i skala": "Rotation & Scale", "Lustro obiektu (X / Y)": "Mirror object (X / Y)", "Zastosuj obrót / skalę": "Apply rotation / scale",
  "Lustro / zastosuj: tylko narysowane kształty (napis czcionką haftu — skala i obrót w panelu N)": "Mirror / apply: drawn shapes only (embroidery-font lettering: scale and rotation in the N panel)", "Wyczyść skalę": "Clear Scale", "Wyczyść położenie": "Clear Location",
  "ściegów": "stitches", Duplikuj: "Duplicate", Kopiuj: "Copy", Wklej: "Paste", Ukryj: "Hide", Usuń: "Delete", "Edycja punktów": "Edit Points", "Kolory czcionki": "Font colors",
  "Napis czcionką haftu jest zawsze edytowalny w panelu Obiekt (tekst, czcionka, wysokość) — punktów się nie edytuje": "Embroidery-font text stays editable in the Object panel (text, font, height); it has no editable points",
  "Czcionka haftu: gotowe satyny liter, generowane od nowa po każdej zmianie.": "Embroidery font: ready-made satin letters, regenerated after every change.",
  "kliknij na tamborku · wysokość = wielkie litery": "click on the hoop · height = capital letters",
  "Czcionki digitalizowane": "Digitized fonts", "gotowe satyny": "ready-made satins", "Czcionki konturowe": "Outline fonts", "wypełniane automatycznie": "filled automatically",
  "Szukaj czcionki…": "Search fonts…", "Czcionki haftu (Ink/Stitch)": "Embroidery fonts (Ink/Stitch)", "Czcionki systemowe": "System fonts",
  "Wczytywanie…": "Loading…", "Zainstaluj Ink/Stitch, żeby dostać 100+ czcionek haftu": "Install Ink/Stitch to get 100+ embroidery fonts",
  // materiały, rodzaje ściegu
  "Koszulka (dzianina)": "T-shirt (knit)", "Bluza / polo": "Sweatshirt / polo", "Tkanina (płótno, jeans)": "Woven (canvas, denim)",
  "Auto — satyna dla napisów i linii": "Auto — satin for lettering and lines", "Tatami (pełne wypełnienie)": "Tatami (full fill)",
  "Konturowe (wzdłuż brzegu)": "Contour (along the edge)", "Gradient (cieniowanie)": "Gradient (shading)",
  "Sierść (postrzępione)": "Fur (ragged)", "Kratka (lekkie tło)": "Cross-hatch (light background)", Satyna: "Satin", "Ścieg prosty": "Running stitch",
  // akcje
  "Otwórz plik": "Open file", "Zapisz projekt": "Save project", "Zapisz projekt jako…": "Save project as…", "Eksport PES": "Export PES",
  Cofnij: "Undo", Ponów: "Redo", Ustawienia: "Settings", "Dopasuj widok": "Frame all", "Pokaż zaznaczony obiekt": "Frame selected",
  Przybliż: "Zoom in", Oddal: "Zoom out", "Skala 1:1": "Zoom 1:1", "Skala 2:1": "Zoom 2:1", "Skala 4:1": "Zoom 4:1", "Skala 8:1": "Zoom 8:1",
  "Tryb edycji punktów (Object / Edit Mode)": "Toggle point editing (Object / Edit Mode)",
  "Następny widok (Haft / Kolory / Oryginał)": "Next view (Stitches / Colors / Original)", "Oryginał obok haftu": "Original beside stitches",
  "Następne narzędzie (wybór / różdżka / lasso)": "Next tool (select / wand / lasso)", "Narzędzie: wybór obiektu": "Tool: select object",
  "Narzędzie: różdżka": "Tool: magic wand", "Narzędzie: lasso": "Tool: lasso", "Narzędzie: pipeta tła": "Tool: background eyedropper",
  "Narzędzie: gumka (oryginał)": "Tool: eraser (original)", "Rysuj: ścieg prosty": "Draw: running stitch", "Rysuj: satyna": "Draw: satin",
  "Rysuj: satyna szynowa": "Draw: rail satin", "Rysuj: wypełnienie": "Draw: fill", Tekst: "Text", "Pokaż za gęste miejsca": "Show overly dense areas",
  "Wyczyść zaznaczenie (cały obraz)": "Clear selection (whole image)", "Odwróć zaznaczenie": "Invert selection",
  "Przesuń (obiekt / zaznaczone punkty)": "Move (object / selected points)", "Obróć (obiekt / punkty; jeden punkt — uchwyty)": "Rotate (object / points; single point — handles)",
  "Skaluj (satyna w Edit Mode: szerokość punktów)": "Scale (satin in Edit Mode: point width)", "Skaluj punkty satyny (zamiast szerokości)": "Scale satin points (instead of width)",
  "Edit: zaznacz wszystkie punkty": "Edit: select all points", "Edit: odznacz punkty": "Edit: deselect points", "Edit: menu typu uchwytów": "Edit: handle type menu",
  "Edit: wyciągnij od końca": "Edit: extrude from end", "Edit: usuń punkty": "Edit: delete points", "Edit: rozpuść punkty": "Edit: dissolve points",
  "Edit: zamknij / otwórz kształt": "Edit: close / open shape", "Edit: podziel odcinki": "Edit: subdivide segments", "Edit: odwróć kierunek": "Edit: reverse direction",
  "Duplikuj obiekt (warstwy haftu)": "Duplicate object (stitch layers)", "Ukryj obiekt": "Hide object", "Ukryj pozostałe obiekty": "Hide other objects",
  "Pokaż wszystkie obiekty": "Show all objects", "Usuń obiekt / wymaż zaznaczony obszar oryginału": "Delete object / erase selected area of original",
  Spacja: "Space",
  // statusy
  "Gotowy.": "Ready.", "Gotowe · {0} obiektów": "Done · {0} objects", "Brak ściegów — zmniejsz tolerancję tła?": "No stitches — lower the background tolerance?",
  "Błąd: ": "Error: ", "Otwarto projekt {0}": "Opened project {0}", "Wczytano {0}": "Loaded {0}", "Nie udało się otworzyć: ": "Could not open: ",
  "Zapisano projekt {0}": "Saved project {0}", "Błąd zapisu projektu: ": "Project save error: ", "Zapisano {0}": "Saved {0}", "Błąd zapisu: ": "Save error: ",
  "Wybrano kolor tła": "Background color picked",
  "Obiekty Oryginału tworzą się z obrazu — przesuwać można obiekty z warstw haftu": "Original objects come from the image — only stitch-layer objects can be moved (bake them first)",
  "Przesuwanie: ruch myszy · klik lub Enter zatwierdza · Esc / prawy anuluje": "Moving: move the mouse · click or Enter confirms · Esc / right click cancels",
  "Edycja punktów: tylko obiekty narysowane na warstwach haftu": "Point editing: only for objects on stitch layers (bake image objects first)",
  "Zaznacz narysowany obiekt, żeby edytować punkty": "Select a drawn object to edit its points",
  "Wpisz tekst na pasku narzędzia": "Type the text in the tool bar", "Dodano tekst — Tab edytuje punkty liter": "Text added — Tab edits letter points",
  "Obraz wypalony do warstwy — obiekty edytujesz jak narysowane (Tab), Oryginał ukryty": "Image baked to a layer — edit the objects like drawn ones (Tab); Original hidden",
  "Dodano obiekt": "Object added", "Zaznaczenie zmienione": "Selection changed", "Bez zaznaczenia — cały obraz": "No selection — whole image",
  "Obraz zmieniony": "Image changed", "Nie ma czego cofnąć": "Nothing to undo", "Nie ma czego ponowić": "Nothing to redo",
  "Cofnięto": "Undone", "Ponowiono": "Redone", "Skrót {0} zabrany z: {1}": "Shortcut {0} taken from: {1}",
  // uchwyty, menu punktów
  Automatyczny: "Automatic", "Wektor (prosto)": "Vector (straight)", Wektor: "Vector", Wyrównany: "Aligned", Wolny: "Free",
  "Przełącz wolny / wyrównany": "Toggle free / aligned", Punkty: "Points", "Typ uchwytów": "Handle type", "Podziel odcinki": "Subdivide",
  "Wyciągnij (koniec / szczebel)": "Extrude (end / rung)", "Wyciągnij od końca": "Extrude from end", "Usuń punkty": "Delete points",
  "Rozpuść punkty": "Dissolve points", "Otwórz kształt": "Open shape", "Zamknij kształt": "Close shape", "Odwróć kierunek": "Reverse direction",
  "Zwęź końce satyny": "Taper satin ends", "Wyrównaj szerokość": "Even out width", "Zaznacz wszystko": "Select all",
  // zakładki
  "Rozmiar i tamborek": "Size and hoop", "Kolory i tło": "Colors and background", "Materiał i ściegi": "Fabric and stitches", Obiekt: "Object", "Wynik i cena": "Result and price",
  // menu górne
  Plik: "File", Edycja: "Edit", "Otwórz…": "Open…", "Eksport PES (maszyna)": "Export PES (machine)", "Podgląd haftu PNG": "Stitch preview PNG",
  "Oryginał PNG bez tła": "Original PNG without background", "Karta haftu (TXT)": "Embroidery card (TXT)",
  "Wypal obraz do edytowalnych obiektów": "Bake image to editable objects", "Moje nici…": "My threads…", "Kalibracja ekranu…": "Screen calibration…",
  "Nowa wersja Nuitori": "New Nuitori version", "Dostępna jest wersja {0} (masz {1}).": "Version {0} is available (you have {1}).",
  "Najpierw zapisz projekt — instalacja uruchomi program ponownie.": "Save your project first — installing restarts the app.",
  "Pobieranie…": "Downloading…", "Zainstaluj i uruchom ponownie": "Install and restart", "Później": "Later",
  "Masz najnowszą wersję": "You have the latest version", "Nie udało się sprawdzić aktualizacji: {0}": "Could not check for updates: {0}",
  "Sprawdź aktualizacje": "Check for updates",
  "Czcionka: ✿ = czcionki haftu Ink/Stitch (gotowe satyny), reszta to czcionki systemowe": "Font: ✿ = Ink/Stitch embroidery fonts (ready-made satins), the rest are system fonts",
  "kliknij na tamborku · wysokość = wielkie litery · napis trafia na nową warstwę": "click on the hoop · height = capital letters · the text goes on a new layer", "Eksport do innej maszyny (DST, JEF, EXP)…": "Export for other machines (DST, JEF, EXP)…",
  "Wesprzyj Nuitori": "Support Nuitori", "Wesprzyj Nuitori…": "Support Nuitori…", Wesprzyj: "Support", "Już wspieram": "I already support", "Nie teraz": "Not now",
  "Nuitori jest darmowe i zostanie darmowe — bez subskrypcji i płatnych funkcji.": "Nuitori is free and will stay free — no subscription, no paid features.",
  "Jeśli program Ci się przydaje, możesz dobrowolnie wesprzeć jego rozwój. Każda kwota pomaga.": "If it is useful to you, you can support its development. Any amount helps.",
  "Ustawienia…": "Settings…", "Cofnij (Ctrl+Z)": "Undo (Ctrl+Z)", "Ponów (Ctrl+Shift+Z)": "Redo (Ctrl+Shift+Z)", "Moje nici": "My threads",
  "Eksport do maszyny (F5)": "Export to machine (F5)",
  // narzędzia
  "Zaznacz obiekt": "Select object", "Pipeta tła": "Background eyedropper", "Różdżka — zaznacz obszar do wyszycia": "Magic wand — select an area to stitch",
  "Lasso — obrysuj obszar do wyszycia": "Lasso — outline an area to stitch", "Ścieg prosty — klikaj punkty (Shift+1)": "Running stitch — click points (Shift+1)",
  "Satyna — klikaj punkty osi (Shift+2)": "Satin — click centerline points (Shift+2)",
  "Satyna szynowa — rysuj oś, potem edytuj obie szyny (Shift+3)": "Rail satin — draw the centerline, then edit both rails (Shift+3)",
  "Wypełnienie — pióro, prostokąt, elipsa (Shift+4)": "Fill — pen, rectangle, ellipse (Shift+4)", "Tekst — kliknij na tamborku (Shift+5)": "Text — click on the hoop (Shift+5)",
  "Gumka — wymaż piksele oryginału (Shift+E)": "Eraser — erase original pixels (Shift+E)",
  "Za gęste miejsca: pomarańczowe — dużo nici, czerwone — za dużo (zrywanie nici, sztywny haft) · Shift+G":
    "Dense areas: orange — a lot of thread, red — too much (thread breaks, stiff embroidery) · Shift+G",
  Wybór: "Select", Różdżka: "Magic wand", Lasso: "Lasso", Gumka: "Eraser", "Satyna szynowa": "Rail satin", Wypełnienie: "Fill",
  Nowe: "New", Dodaj: "Add", Odejmij: "Subtract", "Shift dodaje · Alt odejmuje": "Shift adds · Alt subtracts", Tolerancja: "Tolerance", Szerokość: "Width",
  "Pióro — klikaj punkty": "Pen — click points", "Prostokąt — przeciągnij (Shift = kwadrat)": "Rectangle — drag (Shift = square)",
  "Elipsa — przeciągnij (Shift = koło)": "Ellipse — drag (Shift = circle)", "przeciągnij od rogu": "drag from a corner",
  "klik = punkt · przeciągnij = łuk": "click = point · drag = curve", "nowa warstwa": "new layer", "Tekst…": "Text…",
  "Czcionka (czcionki systemowe)": "Font (system fonts)", Wysokość: "Height", Pogrubienie: "Bold", Kursywa: "Italic",
  "kliknij na tamborku · małe litery (< 6 mm) szyj satyną": "click on the hoop · small letters (< 6 mm) work best as satin",
  Wymaż: "Erase", Przywróć: "Restore", Rozmiar: "Size", "Cofa całą edycję oryginału": "Reverts all edits of the original", "Przywróć oryginał": "Restore original",
  "Usuń tło": "Remove background", "Tolerancja tła": "Background tolerance",
  "Wymazuje ten kolor z oryginału — jak gumka, da się cofnąć": "Erases this color from the original — like the eraser, can be undone",
  "Wytnij tło na stałe": "Cut background permanently", "Typ uchwytów zaznaczonych punktów (V)": "Handle type of selected points (V)",
  "Szer. punktu": "Point width", "Menu punktów (PPM na hafcie)": "Points menu (right click on the canvas)", "Punkty ▾": "Points ▾",
  "Edytuj punkty (Tab)": "Edit points (Tab)", " · obiekt z obrazu": " · object from image",
  "Kopiuje obiekty z obrazu do nowej warstwy jako edytowalne kształty": "Copies image objects to a new layer as editable shapes",
  "Wypal do edycji": "Bake for editing", "Kliknij obiekt na hafcie": "Click an object on the canvas",
  "Wymaż zaznaczony obszar z oryginału (Delete)": "Erase the selected area from the original (Delete)", "Wymaż zaznaczone": "Erase selected",
  "Przywróć wymazane piksele w zaznaczeniu": "Restore erased pixels in the selection", "Przywróć zaznaczone": "Restore selected",
  "Odwróć": "Invert", "Wyczyść zaznaczenie": "Clear selection", " pkt": " pts",
  // widok
  Haft: "Stitches", Kolory: "Colors", Oryginał: "Original", Obok: "Split", Materiał: "Fabric", Dopasuj: "Frame",
  // warstwy
  Warstwy: "Layers", "· góra = szyte na końcu": "· top = sewn last", "Pokaż / ukryj warstwę": "Show / hide layer", "Pokaż / ukryj (H)": "Show / hide (H)",
  "Brak obiektów": "No objects", "Pusta — narysuj coś": "Empty — draw something", "Otwórz obraz albo SVG": "Open an image or SVG",
  "Nowa warstwa haftu (nad aktywną)": "New stitch layer (above the active one)", "Usuń zaznaczony obiekt albo aktywną warstwę (X)": "Delete selected object or active layer (X)",
  "Wyżej — szyty później": "Up — sewn later", "Niżej — szyty wcześniej": "Down — sewn earlier",
  // panele
  Tamborek: "Hoop", "Rozmiar wzoru": "Design size", "Dopasuj do tamborka": "Fit to hoop", "Wzór nie mieści się w tamborku": "The design does not fit the hoop",
  "Kolory i kształty pochodzą z pliku. Zakryte części są wycinane, obrysy szyte satyną albo ściegiem prostym.":
    "Colors and shapes come from the file. Covered parts are cut out, strokes are sewn as satin or running stitch.",
  "Liczba kolorów": "Number of colors", "Min. detal": "Min. detail", Tło: "Background", "Usuń tło (nie wyszywaj)": "Remove background (don't stitch)",
  "Kolor tła": "Background color", Wskaż: "Pick", Ściegi: "Stitches", "Odstęp rzędów": "Row spacing", "Długość ściegu": "Stitch length",
  Kompensacja: "Pull compensation", "Podkład (underlay)": "Underlay", Nić: "Thread", Ścieg: "Stitch", Kierunek: "Direction", Kąt: "Angle",
  "Kierunek ściegu wyznaczają szczeble (punkty o tym samym numerze na obu szynach) — przesuń punkty w Edit Mode.":
    "Stitch direction follows the rungs (points with the same number on both rails) — move points in Edit Mode.",
  "Zakończ edycję punktów": "Finish point editing", Widoczny: "Visible", "Kliknij obiekt na liście albo na podglądzie.": "Click an object in the list or on the canvas.",
  Wynik: "Result", "Zmiany nici": "Color changes", "Obcięcia": "Trims", "Czas haftu": "Sewing time", Cena: "Price", "Brak wzoru": "No design",
  "Kolejność nici": "Thread order", Cennik: "Pricing", "Opłata stała": "Base fee", "Za 1000 ściegów": "Per 1000 stitches",
  "Za gęste miejsca": "Dense areas", "{0} za gęsto · {1} dużo (komórki 1 mm²)": "{0} too dense · {1} dense (1 mm² cells)", "Gęstość OK": "Density OK",
  // stopka, paleta
  "Klik: nić zaznaczonego obiektu (albo do rysowania)": "Click: thread of the selected object (or for drawing)",
  "{0} ściegów · {1} nici · ~{2} min · {3}": "{0} stitches · {1} threads · ~{2} min · {3}",
  // okna
  "Moje nici · Madeira Polyneon": "My threads · Madeira Polyneon",
  "Zaznacz szpulki, które masz — program dobierze kolory tylko z nich. Nic nie zaznaczone = cała paleta.":
    "Tick the spools you own — colors will be matched only from them. Nothing ticked = the whole palette.",
  "Szukaj…": "Search…", "{0} zaznaczonych": "{0} selected", Wyczyść: "Clear", Nawigacja: "Navigation",
  "Zoom do kursora (zamiast do środka widoku)": "Zoom to mouse cursor (instead of view center)", "Odwróć kierunek kółka": "Invert wheel direction",
  "Przeciąganie lewym przyciskiem przesuwa widok": "Left-button drag pans the view",
  "Środkowy przycisk: przesuwanie · Ctrl + środkowy: zoom przeciąganiem.": "Middle button: pan · Ctrl + middle: drag zoom.",
  Historia: "History", "Kroki cofania": "Undo steps", "Skróty klawiszowe": "Keyboard shortcuts", "Przywróć domyślne (Blender)": "Reset to defaults (Blender)",
  "Kliknij skrót, żeby go usunąć. „+” i naciśnij klawisze, żeby dodać (Esc anuluje).": "Click a shortcut to remove it. Click „+” and press keys to add one (Esc cancels).",
  "Usuń skrót": "Remove shortcut", "Naciśnij klawisze…": "Press keys…", "Kalibracja ekranu": "Screen calibration", Skala: "Scale",
  "Przyłóż kartę płatniczą do ekranu i przeciągnij suwak, aż niebieski prostokąt będzie dokładnie jej wielkości. Potem „1:1” pokaże haft w rzeczywistym rozmiarze.":
    "Hold a payment card against the screen and drag the slider until the blue rectangle is exactly its size. Then „1:1” shows the embroidery at real size.",
  Język: "Language", "Zmiana języka działa po ponownym uruchomieniu programu.": "The language change takes effect after restarting the program.",
  "Pusty projekt — rysuj narzędziami po lewej": "Empty project — draw with the tools on the left",
  "Nowy projekt — rysuj narzędziami po lewej": "New project — draw with the tools on the left",
  "Nowy projekt (tylko rysowanie)": "New project (drawing only)", "Nowy projekt": "New project",
  Rysowanie: "Drawing", "Po narysowaniu obiektu od razu Edit Mode (punkty)": "Enter Edit Mode (points) right after drawing an object",
  "Odstęp liter": "Letter spacing", Czcionka: "Font", "Zmiana tekstu odrzuca ręczne zmiany punktów": "Changing the text discards manual point edits",
  Paleta: "Palette", Moje: "Mine", Wszystkie: "All", "Nici użyte w projekcie": "Threads used in the project",
  "Kopiuj obiekt": "Copy object", "Wklej obiekt (pod kursorem)": "Paste object (at cursor)",
  "Skopiowano obiekt — Ctrl+V wkleja pod kursorem": "Object copied — Ctrl+V pastes at the cursor", Wklejono: "Pasted",
  "Zaimportowano obraz {0} — warstwy haftu bez zmian": "Imported image {0} — stitch layers unchanged",
  "Importuj obraz do projektu…": "Import image into project…", "Niezapisane zmiany": "Unsaved changes",
  "Projekt ma niezapisane zmiany. Zapisać przed zamknięciem?": "The project has unsaved changes. Save before closing?",
  Zapisz: "Save", "Nie zapisuj": "Don't save", Anuluj: "Cancel",
  Waluta: "Currency", "Przesuwanie obrazu: ruch myszy · klik lub Enter zatwierdza · Esc / prawy anuluje": "Moving the image: move the mouse · click or Enter confirms · Esc / right click cancels",
  // Viewport
  "Przeciągnij od rogu · Shift = kwadrat / koło": "Drag from a corner · Shift = square / circle",
  "Klik = punkt · przeciągnij = łuk · Enter, dwuklik lub PPM kończy · Backspace cofa punkt · Esc anuluje":
    "Click = point · drag = curve · Enter, double click or right click finishes · Backspace removes a point · Esc cancels",
  "Kliknij na tamborku, żeby wstawić tekst": "Click on the hoop to place the text",
  "Edit Mode · klik / Shift+klik zaznacza · przeciągnij po pustym = prostokąt · G R S · Alt+S szerokość · E wyciągnij · Ctrl+klik dodaje · V uchwyty · PPM menu · Tab wyjście":
    "Edit Mode · click / Shift+click selects · drag on empty = box · G R S · S on satin = width · E extrude · Ctrl+click adds · V handles · right click menu · Tab exits",
  "Tab — edycja punktów · G / R / S — cały kształt": "Tab — edit points · G / R / S — whole shape",
  " · X/Y oś · wpisz wartość · Ctrl przyciąga · Enter / LPM ok · Esc / PPM anuluj": " · X/Y axis · type a value · Ctrl snaps · Enter / LMB ok · Esc / RMB cancel",
  "Wzór {0} × {1} mm": "Design {0} × {1} mm", "Skala {0}%": "Zoom {0}%", "Brak obrazu": "No image",
  "Różdżka: kliknij obszar · Shift dodaj · Alt odejmij": "Wand: click an area · Shift add · Alt subtract",
  "Lasso: obrysuj obszar · Shift dodaj · Alt odejmij": "Lasso: outline an area · Shift add · Alt subtract",
  "Pipeta: kliknij tło, żeby go nie wyszywać": "Eyedropper: click the background to skip stitching it",
  "Gumka: przeciągnij, żeby wymazać piksele · Ctrl+Z cofa": "Eraser: drag to erase pixels · Ctrl+Z undoes",
  "Wybierz różdżkę lub lasso (W), żeby zaznaczyć obszar": "Pick the wand or lasso (W) to select an area",
  "Otwórz zdjęcie, logo albo plik SVG": "Open a photo, logo or SVG file", "Ctrl+O · albo przeciągnij plik na ikonę programu": "Ctrl+O · or drop a file onto the window",
  // curves.js (transformacje)
  "Przesuń {0}": "Move {0}", "Obróć {0}°": "Rotate {0}°", "Szerokość ×{0}": "Width ×{0}", "Skaluj ×{0}": "Scale ×{0}",
  // ThreadPicker
  "Szukaj koloru lub numeru…": "Search color or number…",
};
