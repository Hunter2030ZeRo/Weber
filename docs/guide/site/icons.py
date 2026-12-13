# Small navigation glyphs use a shared 24-unit stroke grid.
paths = {
    'bars': 'M3 6h18M3 12h18M3 18h18',
    'book': 'M12 6Q8 3 2 5v15q6-2 10 1 4-3 10-1V5q-6-2-10 1v15',
    'box': 'M12 2 2.5 7v10l9.5 5 9.5-5V7ZM2.5 7l9.5 5 9.5-5M12 12v10',
    'code': 'm6 6-5 6 5 6m12-12 5 6-5 6M15 2 9 22',
    'spec': 'M4 4h16v16H4zM4 9h16m-11 0v11',
    'glass': 'M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0Zm-2 6 6 6',
    'globe': 'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2c-6 5-6 15 0 20 6-5 6-15 0-20Z',
    'down': 'm5 9 7 7 7-7',
    'moon': 'M21 14A10 10 0 0 1 10 3a9.6 9.6 0 1 0 11 11Z',
    'sun': 'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 1v2m0 18v2M1 12h2m18 0h2M4 4l2 2m12 12 2 2M4 20l2-2M18 6l2-2',
    'external': 'M13 3h8v8m0-8L10 14m-1-9H4v15h15v-5',
    'copy': 'M9 8h10q2 0 2 2v9q0 2-2 2h-9q-2 0-2-2V9q0-1 1-1ZM4 16q-2 0-2-2V4q0-2 2-2h10q2 0 2 2',
    'terminal': 'M4 4h16q2 0 2 2v12q0 2-2 2H4q-2 0-2-2V6q0-2 2-2Zm2 5 3 3-3 3m6 0h5',
    'info': 'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M12 11v6m0-11v1',
}
icons = {name: f'<svg class="i-{name}" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>' for name, d in paths.items()}
icons['github'] = '<svg aria-hidden="true" viewBox="0 0 24 24" fill="currentColor"><path d="M12 .6A11.6 11.6 0 0 0 8.3 23.2c.6.1.8-.3.8-.6v-2.2c-3.4.7-4.1-1.5-4.1-1.5-.5-1.4-1.4-1.7-1.4-1.7-1.1-.8.1-.8.1-.8 1.2.1 1.9 1.3 1.9 1.3 1.1 1.9 2.9 1.3 3.5 1 .1-.8.4-1.3.8-1.6-2.7-.3-5.5-1.3-5.5-6a4.7 4.7 0 0 1 1.3-3.2c-.1-.3-.5-1.6.1-3.2 0 0 1-.3 3.4 1.2a12 12 0 0 1 6.2 0c2.3-1.5 3.4-1.2 3.4-1.2.6 1.6.2 2.9.1 3.2a4.7 4.7 0 0 1 1.3 3.2c0 4.7-2.8 5.7-5.5 6 .5.4.8 1.2.8 2.3v3.2c0 .3.2.7.8.6A11.6 11.6 0 0 0 12 .6Z"/></svg>'
