import { describe, expect, it } from 'vitest'
import { latestSite, namedFiles, siteTurnFor, turnNeedsFileTools } from '@/lib/turnRouting'

const cases: Array<[string, string, boolean]> = [
  ['en', 'Read notes.md and tell me the title', true],
  ['en', 'Write the sources into sources.md', true],
  ['en', 'Look in the project folder for the contract', true],
  ['en', 'What is the current LTS version of Node.js?', false],
  ['en', 'What does the attached file say?', false],
  ['de', 'Lies vertrag.pdf und nenne die Frist', true],
  ['de', 'Schreib die Quellen in quellen.md', true],
  ['de', 'Schau im Projektordner nach dem Vertrag', true],
  ['de', 'Was kostet ein Wartungsvertrag für Klimaanlagen in Bayern ungefähr?', false],
  ['de', 'Was steht in der angehängten Datei?', false],
  ['es', 'Lee contrato.pdf y dime la fecha', true],
  ['es', 'Escribe las fuentes en fuentes.md', true],
  ['es', 'Mira en la carpeta del proyecto', true],
  ['es', '¿Cuánto cuesta un contrato de mantenimiento?', false],
  ['es', '¿Qué dice el archivo adjunto?', false],
  ['fr', 'Lis contrat.pdf et dis-moi la date', true],
  ['fr', 'Écris les sources dans sources.md', true],
  ['fr', 'Regarde dans le dossier du projet', true],
  ['fr', 'Quel est le prix d’un contrat de maintenance ?', false],
  ['fr', 'Que dit le fichier joint ?', false],
  ['tr', 'sozlesme.pdf dosyasını oku', true],
  ['tr', 'Kaynakları kaynaklar.md içine yaz', true],
  ['tr', 'Proje klasörüne bak', true],
  ['tr', 'Bir bakım sözleşmesi yaklaşık ne kadar?', false],
  ['tr', 'Ekli dosyada ne yazıyor?', false],
]

describe('turnNeedsFileTools', () => {
  it.each(cases)('%s: %s → %s', (_locale, text, expected) => {
    expect(turnNeedsFileTools(text)).toBe(expected)
  })

  it('does not treat a plain question that mentions Node.js as a file', () => {
    expect(turnNeedsFileTools('Reply with the single word PONG')).toBe(false)
    expect(turnNeedsFileTools('What is Node.js used for?')).toBe(false)
  })

  it('does not treat a link to a document as a local file', () => {
    expect(turnNeedsFileTools('What does https://example.com/guide.pdf say?')).toBe(false)
    expect(turnNeedsFileTools('Summarise www.example.com/notes.md')).toBe(false)
  })
})

describe('siteTurnFor', () => {
  const site = { path: '/out/sites/chairs/index.html', name: 'Chairs', kind: 'site' }
  const report = { path: '/out/report.md', name: 'report.md', kind: 'document' }
  const built = [
    { role: 'user' },
    { role: 'assistant', artifacts: [site] },
    { role: 'user' },
    { role: 'assistant', artifacts: [report] },
  ]
  const turn = (over: Partial<Parameters<typeof siteTurnFor>[0]>) =>
    siteTurnFor({ kind: null, text: 'Make the headline bigger', messages: [], ...over })

  it('builds a new site when the app says a site is asked for', () => {
    expect(turn({ kind: 'site', text: 'Create a website for my bakery' })).toEqual({ site: null })
    // Also in a chat that built one before: it asks for another one.
    expect(turn({ kind: 'site', messages: built })).toEqual({ site: null })
  })

  it('changes the site at hand when the message speaks of it as being there', () => {
    const ask = { kind: 'site_change', text: 'Make the website blue' }
    expect(turn({ ...ask, messages: built })).toEqual({ site: site.path })
    // A chat that built none has none to change: one is built.
    expect(turn(ask)).toEqual({ site: null })
    expect(turn({ ...ask, messages: [{ artifacts: [report] }] })).toEqual({ site: null })
  })

  it('is no site turn in a chat that built no site', () => {
    expect(turn({})).toBeNull()
    expect(turn({ messages: [{ artifacts: [report] }] })).toBeNull()
  })

  it('stays with the site this chat built, whatever was made after it', () => {
    expect(latestSite(built)).toBe(site.path)
    expect(turn({ messages: built })).toEqual({ site: site.path })
    // A page of the site may be named.
    expect(turn({ messages: built, text: 'Add a team section to about.html' })).toEqual({
      site: site.path,
    })
    // A question is a turn about the site too: the app shows it again only when pages changed.
    expect(turn({ messages: built, text: 'Which fonts did you use?' })).toEqual({
      site: site.path,
    })
  })

  it('takes the latest site when the chat built two', () => {
    const second = { path: '/out/sites/tables/index.html', name: 'Tables', kind: 'site' }
    expect(latestSite([...built, { artifacts: [report, second] }])).toBe(second.path)
  })

  it('leaves a turn that asks for something else alone', () => {
    // A picture, a sound, a video or a document is made the usual way.
    for (const kind of ['image', 'audio', 'video', 'document']) {
      expect(turn({ messages: built, kind })).toBeNull()
    }
    // A file that is no page, or the project folder, is a file turn.
    expect(turn({ messages: built, text: 'Summarise report.pdf' })).toBeNull()
    expect(turn({ messages: built, text: 'Compare index.html with notes.md' })).toBeNull()
    expect(turn({ messages: built, text: 'What is in the project folder?' })).toBeNull()
  })

  it('leaves a turn about a program or a data file alone', () => {
    // These are run or analysed: a site turn offers neither skills nor programs.
    for (const text of [
      'Run analyze.py',
      'Analyse data.parquet',
      'Plot the columns of survey.tsv with analysis.R',
      'Führe auswertung.ipynb aus',
      'Was steht in export.sqlite?',
      'Unzip photos.zip',
      'Check "server.log" for errors',
    ]) {
      expect(turn({ messages: built, text })).toBeNull()
    }
  })

  it('takes a file of R with a name of one letter for a file', () => {
    for (const text of [
      'Run x.R',
      'Run "x.R"',
      'Run X.R',
      'Run X.R.',
      'Source a.r, then plot the result',
      'Run x.R. Then show me the plot.',
      'Führe "M.R" aus',
    ]) {
      expect(turn({ messages: built, text })).toBeNull()
    }
  })

  it('takes capitals for a file after a word that asks for a program', () => {
    for (const text of [
      'Run X.R. Then show me the plot.',
      'Please source X.R. Afterwards plot the result.',
      'Starte X.R. Dann zeig mir das Diagramm.',
      'Ejecuta el script X.R. Luego muestra el gráfico.',
      'Lance X.R. Ensuite montre le graphique.',
    ]) {
      expect(turn({ messages: built, text })).toBeNull()
    }
    // A person is still a person, also at the start of a sentence.
    for (const text of ['J.R. Smith wrote this. Add it as a quote', 'Add a quote by J.R. Smith']) {
      expect(turn({ messages: built, text })).toEqual({ site: site.path })
    }
  })

  it('takes a script for a program only where the message asks to run it', () => {
    for (const text of [
      'Run analyze.js',
      'Run node analyze.mjs',
      'Execute `build.cjs` and show me the output',
      'Starte auswertung.js',
    ]) {
      expect(turn({ messages: built, text })).toBeNull()
    }
    // Named in a sentence about the site, a script is no other work.
    for (const text of [
      'Write it in Node.js style, but calmer',
      'The menu must work without menu.js',
      'Make it look like the Next.js homepage',
    ]) {
      expect(turn({ messages: built, text })).toEqual({ site: site.path })
    }
    // And no script switches the file tools on.
    expect(turnNeedsFileTools('Run analyze.js')).toBe(false)
  })

  it('sees a file name in the quotes people and code use', () => {
    for (const text of [
      'Run `analyze.py`',
      'Analyse `data.parquet` and tell me what is in it',
      'Fasse „bericht.pdf“ zusammen',
      'Résume «rapport.docx»',
      'Summarise “report.pdf”',
      "Check 'server.log' for errors",
    ]) {
      expect(turn({ messages: built, text })).toBeNull()
    }
    // A page in such quotes is still part of the site.
    expect(turn({ messages: built, text: 'Make `about.html` shorter' })).toEqual({
      site: site.path,
    })
    // And a document in them switches the file tools on, like one without.
    expect(turnNeedsFileTools('Summarise `report.pdf`')).toBe(true)
    expect(turnNeedsFileTools('Fasse „bericht.pdf“ zusammen')).toBe(true)
    expect(namedFiles('Compare `a.csv` with “b.csv” and «c.csv»')).toEqual([
      'a.csv',
      'b.csv',
      'c.csv',
    ])
  })

  it('still takes what belongs to a site as a turn about it', () => {
    for (const text of [
      'Make the headline in styles.css bigger',
      'Use logo.png in the header',
      'Make it look more like tiffany.com',
      'Add a quote by J.R. Smith',
      'Add a quote by J.R.R. Tolkien',
      'Zitat von J.R. Müller auf die Startseite',
      'Write it in Node.js style, but calmer',
    ]) {
      expect(turn({ messages: built, text })).toEqual({ site: site.path })
    }
  })

  it('does not let a program or a data file switch the file tools on', () => {
    // Those read documents. A program runs with a skill, in a project that has one.
    expect(turnNeedsFileTools('Run analyze.py')).toBe(false)
    expect(turnNeedsFileTools('Analyse data.parquet')).toBe(false)
  })
})
