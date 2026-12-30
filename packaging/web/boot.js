// Loads the program into the page and says so when it cannot run, or runs no longer. One tab
// at a time has the settings (the browser's storage is the same for all of them).

const TEXTS = {
  de: {
    loading: 'Paxon wird geladen …',
    other: 'Paxon ist schon in einem anderen Tab offen.',
    here: 'Hier verwenden',
    taken: 'Paxon läuft jetzt in einem anderen Tab.',
    stopped: 'Paxon ist wegen eines Fehlers stehen geblieben. Die Verbindungen hält der Core.',
    reload: 'Neu laden',
    failed: 'Paxon startet in diesem Browser nicht:',
    mobile: 'Das Paxon-Fenster ist für den Browser am Rechner gemacht. Für Handy und Tablet gibt es die App Paxon Remote.',
    go: 'Trotzdem öffnen',
  },
  en: {
    loading: 'Loading Paxon …',
    other: 'Paxon is already open in another tab.',
    here: 'Use it here',
    taken: 'Paxon now runs in another tab.',
    stopped: 'Paxon has stopped because of an error. The core keeps the connections.',
    reload: 'Reload',
    failed: 'Paxon does not start in this browser:',
    mobile: 'The Paxon window is made for the browser of a computer. For phones and tablets there is the app Paxon Remote.',
    go: 'Open it anyway',
  },
  fr: {
    loading: 'Chargement de Paxon…',
    other: 'Paxon est déjà ouvert dans un autre onglet.',
    here: 'L’utiliser ici',
    taken: 'Paxon tourne maintenant dans un autre onglet.',
    stopped: 'Paxon s’est arrêté à cause d’une erreur. Le core garde les connexions.',
    reload: 'Recharger',
    failed: 'Paxon ne démarre pas dans ce navigateur :',
    mobile: 'La fenêtre de Paxon est faite pour le navigateur d’un ordinateur. Pour téléphones et tablettes, il y a l’application Paxon Remote.',
    go: 'Ouvrir quand même',
  },
  es: {
    loading: 'Cargando Paxon…',
    other: 'Paxon ya está abierto en otra pestaña.',
    here: 'Usarlo aquí',
    taken: 'Paxon funciona ahora en otra pestaña.',
    stopped: 'Paxon se ha detenido por un error. El core mantiene las conexiones.',
    reload: 'Recargar',
    failed: 'Paxon no arranca en este navegador:',
    mobile: 'La ventana de Paxon está hecha para el navegador de un ordenador. Para móviles y tabletas está la aplicación Paxon Remote.',
    go: 'Abrir de todos modos',
  },
  it: {
    loading: 'Caricamento di Paxon…',
    other: 'Paxon è già aperto in un’altra scheda.',
    here: 'Usalo qui',
    taken: 'Paxon è ora in esecuzione in un’altra scheda.',
    stopped: 'Paxon si è fermato per un errore. Il core mantiene le connessioni.',
    reload: 'Ricarica',
    failed: 'Paxon non si avvia in questo browser:',
    mobile: 'La finestra di Paxon è fatta per il browser di un computer. Per telefoni e tablet c’è l’app Paxon Remote.',
    go: 'Apri comunque',
  },
  pt: {
    loading: 'A carregar o Paxon…',
    other: 'O Paxon já está aberto noutro separador.',
    here: 'Usar aqui',
    taken: 'O Paxon está agora noutro separador.',
    stopped: 'O Paxon parou devido a um erro. O core mantém as ligações.',
    reload: 'Recarregar',
    failed: 'O Paxon não arranca neste browser:',
    mobile: 'A janela do Paxon foi feita para o browser de um computador. Para telemóveis e tablets existe a aplicação Paxon Remote.',
    go: 'Abrir mesmo assim',
  },
  nl: {
    loading: 'Paxon wordt geladen…',
    other: 'Paxon is al open in een ander tabblad.',
    here: 'Hier gebruiken',
    taken: 'Paxon draait nu in een ander tabblad.',
    stopped: 'Paxon is door een fout gestopt. De core houdt de verbindingen vast.',
    reload: 'Opnieuw laden',
    failed: 'Paxon start niet in deze browser:',
    mobile: 'Het Paxon-venster is gemaakt voor de browser op een computer. Voor telefoon en tablet is er de app Paxon Remote.',
    go: 'Toch openen',
  },
};

/** An access line behind the `#` holds a key: it goes out of the address at once, before anything
 * else, and waits for the program in this tab's storage. */
function takeAccess() {
  if (!/^#paxon(:|%3a)/i.test(location.hash)) return false;
  sessionStorage.setItem('paxon-access', location.hash.slice(1));
  history.replaceState(null, '', location.pathname);
  return true;
}
takeAccess();
addEventListener('hashchange', () => takeAccess() && dispatchEvent(new Event('paxon-access')));

// a file dropped beside the program's windows would open in place of the page
for (const name of ['dragover', 'drop']) {
  addEventListener(name, (e) => {
    e.preventDefault();
    if (e.dataTransfer && !(e.target instanceof HTMLCanvasElement)) e.dataTransfer.dropEffect = 'none';
  });
}

const language = navigator.language.slice(0, 2).toLowerCase();
const t = TEXTS[language] ?? TEXTS.en;
document.documentElement.lang = language in TEXTS ? language : 'en';
const note = document.getElementById('note');

/** Shows `text` in place of the program, with `buttons` ([caption, address or function]). */
function say(text, buttons = []) {
  document.getElementById('text').textContent = text;
  document.getElementById('buttons').replaceChildren(
    ...buttons.map(([caption, does]) => {
      const e = document.createElement(typeof does === 'string' ? 'a' : 'button');
      e.textContent = caption;
      if (typeof does === 'string') e.href = does;
      else e.onclick = does;
      return e;
    }),
  );
  note.hidden = false;
}

const reload = [[t.reload, () => location.reload()]];

/** Ends what runs in this tab for good: `text` stands over it. */
function end(text) {
  // (nothing of the program may go on: its window, its connection, its timers)
  sessionStorage.setItem('paxon-ended', text);
  location.reload();
}

/** Resolves once this tab has the lock; `steal`: the one that has it gives it up. */
function lock(steal) {
  if (!navigator.locks) return Promise.resolve(true);
  return new Promise((done) => {
    navigator.locks
      .request('paxon', steal ? { steal } : { ifAvailable: true }, (l) => {
        done(l !== null);
        // held as long as the tab is there
        return l && new Promise(() => {});
      })
      .catch(() => end(t.taken));
  });
}

async function start() {
  say(t.loading);
  try {
    const { default: init, run } = await import('./paxon_web.js');
    await init();
    addEventListener('paxon-stopped', () => say(t.stopped, reload));
    run();
    note.hidden = true;
  } catch (e) {
    say(`${t.failed} ${e.message ?? e}`, reload);
  }
}

async function begin() {
  const ended = sessionStorage.getItem('paxon-ended');
  sessionStorage.removeItem('paxon-ended');
  const take = [[t.here, async () => (await lock(true)) && start()]];
  if (ended) say(ended, take);
  else if (await lock(false)) await start();
  else say(t.other, take);
}

if (matchMedia('(pointer: coarse) and (max-width: 900px)').matches) {
  say(t.mobile, [['Paxon Remote', 'https://remote.paxon.app/'], [t.go, begin]]);
} else {
  begin();
}
