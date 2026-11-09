import { defineApp } from '@weber/runtime';
import * as monaco from 'monaco-editor/editor/editor.api';
import * as typescript from 'monaco-editor/languages/features/typescript/register';
import 'monaco-editor/languages/definitions/typescript/register';
import EditorWorker from 'monaco-editor/editor/editor.worker?worker';
import TypeScriptWorker from 'monaco-editor/languages/features/typescript/ts.worker?worker';

const report = (data: object) => (window as any).weberHostCall(JSON.stringify({ action: 'telemetry', data }));
const frames = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
window.addEventListener('error', event => report({ stage: 'failure', message: event.message }));
window.addEventListener('unhandledrejection', event => report({ stage: 'failure', message: String(event.reason) }));

defineApp({ title: 'Weber · Monaco resource workload', mount(root) {
  const workers: Worker[] = [];
  let replies = 0, generation = 0, characters = 0, changed: monaco.IDisposable;
  (self as any).MonacoEnvironment = { getWorker(_id: string, label: string) {
    const worker = label === 'typescript' || label === 'javascript' ? new TypeScriptWorker() : new EditorWorker();
    workers.push(worker);
    worker.addEventListener('error', event => report({ stage: 'failure', message: event.message }));
    worker.addEventListener('message', event => {
      if (Array.isArray(event.data?.res) && event.data.res.some((item: any) => item.code === 2322)) replies++;
    });
    report({ stage: 'resource-worker-created', label, count: workers.length });
    return worker;
  } };
  root.innerHTML = '<style>html,body{margin:0;width:100%;height:100%;overflow:hidden}#aot-dom-root,#editor{width:100%;height:100%}</style><div id="editor"></div>';
  const container = root.querySelector<HTMLElement>('#editor')!;
  const source = Array.from({ length: 500 }, (_, i) => `const line${i}: number = ${i};`).join('\n');
  const create = (language: string) => {
    const model = monaco.editor.createModel(source, language, monaco.Uri.parse(`file:///weber/resource-${generation++}.ts`));
    const editor = monaco.editor.create(container, { model, theme: 'vs-dark', automaticLayout: true,
      minimap: { enabled: false }, fontSize: 16, fontFamily: 'monospace', scrollBeyondLastLine: false });
    changed = model.onDidChangeContent(() => {
      characters++;
      report({ stage: 'input-update', changes: characters, length: model.getValueLength() });
      if (characters === 80) report({ stage: 'resource-typing-done', line: model.getLineContent(1), length: model.getValueLength() });
    });
    editor.focus();
    return { editor, model };
  };
  let current: ReturnType<typeof create> | undefined = create('plaintext');
  const disposeEditor = () => { if (current) { changed.dispose(); current.editor.dispose(); current.model.dispose(); current = undefined; } };
  let busy = false;
  const keys = async (event: KeyboardEvent) => {
    if (!['F7', 'F8', 'F10', 'F12'].includes(event.key)) return;
    event.preventDefault();
    if (event.key === 'F12') { location.href = 'weber://close'; return; }
    if (busy) throw new Error('Overlapping performance commands');
    busy = true;
    try {
      if (event.key === 'F7') {
        const start = performance.now();
        monaco.editor.setModelLanguage(current!.model, 'typescript');
        const proxy = await (await typescript.getTypeScriptWorker())(current!.model.uri);
        current!.model.setValue('const mismatch: number = "text";\n' + source);
        const diagnostics = await proxy.getSemanticDiagnostics(current!.model.uri.toString());
        if (!diagnostics.some(item => item.code === 2322) || !replies) throw new Error('No actual TypeScript Worker diagnostic reply');
        current!.model.setValue(source); characters = 0; current!.editor.setPosition({ lineNumber: 1, column: 1 }); current!.editor.focus();
        report({ stage: 'resource-worker-ready', durationMs: performance.now() - start, workers: workers.length, lines: current!.model.getLineCount() });
      }
      if (event.key === 'F8') {
        const start = performance.now();
        for (let i = 0; i < 30; i++) {
          disposeEditor(); current = create('typescript'); await frames();
          if (monaco.editor.getModels().length !== 1) throw new Error('Editor models retained after disposal');
        }
        report({ stage: 'resource-cycles-done', cycles: 30, durationMs: performance.now() - start, models: monaco.editor.getModels().length, workers: workers.length });
      }
      if (event.key === 'F10') {
        disposeEditor(); workers.forEach(worker => worker.terminate()); root.textContent = 'Editor and workers disposed'; await frames();
        report({ stage: 'resource-disposed', models: monaco.editor.getModels().length, terminatedWorkers: workers.length });
      }
    } finally { busy = false; }
  };
  window.addEventListener('keydown', keys, true);
  void frames().then(() => {
    if (!container.querySelector('.view-line') || current!.editor.getLayoutInfo().width < 100) throw new Error('Editor not laid out');
    const layout = current!.editor.getLayoutInfo();
    report({ stage: 'ready', workload: 'monaco-resource-v1', lines: 500, length: source.length, language: 'plaintext', workers: workers.length,
      viewport: { width: innerWidth, height: innerHeight, devicePixelRatio, editorWidth: layout.width, editorHeight: layout.height } });
  });
  return () => { window.removeEventListener('keydown', keys, true); disposeEditor(); workers.forEach(worker => worker.terminate()); };
} });
