import '@fontsource/alfa-slab-one/400.css';
import '@fontsource/bitter/400.css';
import '@fontsource/bitter/700.css';
import '@fontsource/unifrakturcook/700.css';
import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

mount(App, { target: document.getElementById('app')! });
