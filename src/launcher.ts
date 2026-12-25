import { Channel, invoke } from '@tauri-apps/api/core';

// What src-tauri/src/main.rs answers.
export type Home = { directx: boolean; launcher: string; installed: string | null; protocol: number | null };
export type Newest = { version: string; date: string; notes: string; outdated: boolean };
export type Server = { server: boolean; protocol: number | null; online: number };
export type Story = { headline: string; text: string; date: string; picture: string | null };
/** Who is logged in. character: nothing before they picked a name in the game. */
export type Pass = { username: string; character: string | null };
export type Progress = { step: 'checking' | 'downloading' | 'finishing'; done: number; total: number };

const telling = (tell: (now: Progress) => void) => new Channel<Progress>(tell);

export const home = () => invoke<Home>('home');
export const newest = () => invoke<Newest>('newest');
/** The front page: what it was last time, or the newest. */
export const news = (saved: boolean) => invoke<Story[]>('news', { saved });
export const server = () => invoke<Server>('server');
/** Who was logged in last time, or whether that still works. */
export const pass = (saved: boolean) => invoke<Pass | null>('pass', { saved });
/** Opens the browser and waits for it. Nothing, if it was cancelled. */
export const signIn = () => invoke<Pass | null>('sign_in');
export const signInAgain = () => invoke<void>('sign_in_again');
export const cancelSignIn = () => invoke<void>('cancel_sign_in');
export const signOut = () => invoke<void>('sign_out');
/** Brings the launcher itself up to date. If there was anything new, it restarts and this never ends. */
export const renew = (tell: (now: Progress) => void) => invoke<void>('renew', { tell: telling(tell) });
export const install = (repair: boolean, tell: (now: Progress) => void) =>
	invoke<void>('install', { repair, tell: telling(tell) });
/** Starts the game and closes the launcher. offline: with the character that only exists on this computer. directx: instead of Vulkan. */
export const play = (offline: boolean, directx: boolean) => invoke<void>('play', { offline, directx });

const MB = 1024 * 1024;
export const size = (bytes: number) => (bytes < 10 * MB ? (bytes / MB).toFixed(1) : Math.round(bytes / MB)) + ' MB';
