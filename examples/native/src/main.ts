import { invoke, subscribe } from '@weber/sdk/backend';
import { defineApp } from '@weber/runtime';
import './style.css';

defineApp({
  title: 'Native Counter',
  mount(root) {
    const main = document.createElement('main');
    const title = document.createElement('h1');
    const count = document.createElement('output');
    const increment = document.createElement('button');
    const status = document.createElement('p');
    title.textContent = 'Native Counter';
    count.id = 'counter';
    count.textContent = '…';
    count.setAttribute('aria-label', 'Count');
    increment.id = 'increment';
    increment.textContent = 'Increment';
    increment.disabled = true;
    status.id = 'backend-status';
    status.setAttribute('role', 'status');
    status.textContent = 'Connecting to Rust…';
    main.append(title, count, increment, status);
    root.append(main);

    const showError = (error: unknown) => {
      status.textContent = error instanceof Error ? error.message : String(error);
    };
    const stop = subscribe<number>('counter.watch', null, value => {
      count.value = String(value);
      status.textContent = 'Rust backend connected';
      increment.disabled = false;
    }, { onError: showError });
    increment.addEventListener('click', () => {
      void invoke<number>('counter.increment').catch(showError);
    });
    return () => {
      stop();
      main.remove();
    };
  }
});
