import { Channel, invoke } from '@tauri-apps/api/core';

// What src-tauri/src/main.rs answers.
export type Home = { launcher: string; installed: string | null; protocol: number | null };
export type Newest = { version: string; date: string; notes: string; outdated: boolean };
export type Server = { server: boolean; protocol: number | null; online: number };
export type Story = { headline: string; text: string; date: string; picture: string | null };
export type Progress = { step: 'checking' | 'downloading' | 'finishing'; done: number; total: number };

const telling = (tell: (now: Progress) => void) => new Channel<Progress>(tell);

export const home = () => invoke<Home>('home');
export const newest = () => invoke<Newest>('newest');
/** The front page: what it was last time, or the newest. */
export const news = (saved: boolean) => invoke<Story[]>('news', { saved });
export const server = () => invoke<Server>('server');
/** Brings the launcher itself up to date. If there was anything new, it restarts and this never ends. */
export const renew = (tell: (now: Progress) => void) => invoke<void>('renew', { tell: telling(tell) });
export const install = (repair: boolean, tell: (now: Progress) => void) =>
	invoke<void>('install', { repair, tell: telling(tell) });
/** Starts the game and closes the launcher. offline: with the character that only exists on this computer. */
export const play = (offline: boolean) => invoke<void>('play', { offline });

const MB = 1024 * 1024;
export const size = (bytes: number) => (bytes < 10 * MB ? (bytes / MB).toFixed(1) : Math.round(bytes / MB)) + ' MB';
