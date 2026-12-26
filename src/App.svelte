<script lang="ts">
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { onMount } from 'svelte';
	import body from './art/Body.webp';
	import photo from './art/Photo.webp';
	import skull from './art/Skull.webp';
	import { fit } from './fit.ts';
	import * as launcher from './launcher.ts';
	import Logo from './Logo.svelte';
	import Newspaper from './Newspaper.svelte';
	import Table from './Table.svelte';

	/** Until there is real news: the story behind the game's menu. */
	const FIRST: launcher.Story = {
		headline: 'Local skeleton loses head',
		text: 'A resident of the Skeletal Crypt has been looking for his head since last night. It was seen on a barrel, in excellent spirits. King Mortivar has no comment.',
		date: '',
		picture: photo
	};
	type Phase = 'checking' | 'absent' | 'working' | 'ready' | 'starting';
	let phase = $state<Phase>('checking');
	let home = $state<launcher.Home>();
	let release = $state<launcher.Newest>();
	let server = $state<launcher.Server | null>();
	let stories = $state<launcher.Story[]>([]);
	let pass = $state<launcher.Pass | null>(null);
	/** Waiting for the browser. */
	let signing = $state(false);
	/** Just logged in, so the stamp comes down. */
	let admitted = $state(false);
	/** Which story is on the front page. */
	let turned = $state(0);
	let section = $state<'news' | 'patch'>('news');
	let progress = $state<launcher.Progress>();
	/** What is being fetched, for the line below the bar. */
	let what = $state('');
	let problem = $state('');
	/** What is wrong with the login. Looking for updates doesn't wipe this away. */
	let doubt = $state('');
	let speed = $state(0);
	let menu = $state(false);
	/** What looking for updates from the menu came to. */
	let found = $state('');
	/** The slip of paper that explains the offline profile. */
	let slip = $state(false);
	let paper = $state<'waiting' | 'flying' | 'opening' | 'open'>('waiting');
	let hit = $state(false);
	let still = $state(localStorage.getItem('still') === 'yes');

	/** For PCs where Vulkan doesn't work. Only Windows has the choice. */
	let directx = $state(localStorage.getItem('graphics') === 'directx');

	const today = new Date().toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
	const shown = $derived(stories.length ? stories : [FIRST]);
	const story = $derived(shown[turned % shown.length]);
	const notes = $derived((release?.notes ?? '').split('\n').map((line) => line.trim()).filter(Boolean));
	const patch = $derived(release ? `What's new in ${release.version}` : 'No patch notes yet');
	const share = $derived(progress?.total ? progress.done / progress.total : 0);
	const known = $derived(phase === 'working' && progress?.step !== 'checking' && !!progress?.total);
	const button = $derived.by(() => {
		if (phase === 'checking') return 'Checking for updates';
		if (phase === 'starting') return 'Starting';
		if (phase === 'absent') return release ? 'Install' : 'Try again';
		if (signing) return 'Waiting for browser';
		return pass ? 'Play online' : 'Log in with Discord';
	});
	const doing = $derived.by(() => {
		if (phase === 'absent') return release ? `Version ${release.version}` : '';
		if (phase !== 'working') return home?.installed ? `Version ${home.installed}` : '';
		if (progress?.step === 'downloading' && progress.total)
			return `${launcher.size(progress.done)} of ${launcher.size(progress.total)}` + (speed ? `, ${launcher.size(speed)}/s` : '');
		return progress?.step === 'finishing' ? 'Finishing' : 'Checking files';
	});
	const report = $derived.by(() => {
		if (server === undefined) return { up: false, word: '...', line: 'Asking the server' };
		if (!server?.server) return { up: false, word: 'Closed', line: 'The server is offline' };
		// The game is up to date but the server isn't, or the other way around.
		if (phase === 'ready' && home?.protocol && server.protocol !== home.protocol)
			return { up: false, word: 'Updating', line: 'Online play is back soon' };
		return { up: true, word: 'Live', line: server.online === 1 ? 'adventurer online' : 'adventurers online' };
	});

	let measured = { at: 0, done: 0 };
	function tell(now: launcher.Progress) {
		progress = now;
		const at = performance.now();
		if (now.step !== 'downloading' || now.done < measured.done || !measured.at) measured = { at, done: now.done };
		else if (at - measured.at > 1000) {
			speed = ((now.done - measured.done) / (at - measured.at)) * 1000;
			measured = { at, done: now.done };
		}
	}

	function begin(name: string) {
		what = name;
		problem = '';
		speed = 0;
		progress = undefined;
		measured = { at: 0, done: 0 };
	}

	/** Whether it could also look for a new launcher. */
	async function check() {
		let looked = true;
		phase = 'checking';
		begin('Updating the launcher');
		home = await launcher.home();
		try {
			// Both at once, but a new launcher goes first: the newest game may need it.
			const looking = launcher.newest();
			looking.catch(() => {});
			await launcher.renew((now) => {
				phase = 'working';
				tell(now);
			}).catch((err) => {
				looked = false;
				console.warn('No launcher update:', err);
			});
			phase = 'checking';
			release = await looking;
		} catch (err) {
			problem = home.installed ? `${err}. You can still play the version you have.` : `${err}`;
			phase = home.installed ? 'ready' : 'absent';
			return looked;
		}
		if (!release.outdated) phase = 'ready';
		else if (home.installed) await install(false);
		else phase = 'absent';
		return looked;
	}

	/** From the menu, which says how it went. An update starts by itself, as when opening. */
	async function look() {
		found = '';
		try {
			const looked = await check();
			if (problem) found = "That didn't work";
			else if (phase === 'absent') found = `Version ${release?.version} is ready to install`;
			else found = looked ? 'Everything is up to date' : "The game is up to date. Couldn't check the launcher";
		} catch (err) {
			problem = `${err}`;
			found = "That didn't work";
			phase = home?.installed ? 'ready' : 'absent';
		}
	}

	function toggleMenu() {
		menu = !menu;
		found = '';
	}

	async function install(repair: boolean) {
		menu = false;
		begin(repair ? 'Repairing' : home?.installed ? 'Updating' : 'Installing');
		phase = 'working';
		try {
			await launcher.install(repair, tell);
			if (release) release.outdated = false;
		} catch (err) {
			problem = `${err}`;
		}
		home = await launcher.home();
		phase = home.installed ? 'ready' : 'absent';
	}

	async function start(offline: boolean) {
		const before = phase;
		slip = false;
		phase = 'starting';
		problem = '';
		try {
			await launcher.play(offline, directx);
		} catch (err) {
			problem = `${err}`;
			phase = before;
		}
	}

	function press() {
		if (phase === 'absent') return release ? install(false) : check();
		if (phase === 'ready') return pass ? start(false) : signIn();
	}

	async function signIn() {
		if (signing) return;
		signing = true;
		problem = doubt = '';
		try {
			const got = await launcher.signIn();
			if (got) {
				pass = got;
				admitted = true;
			}
		} catch (err) {
			problem = `${err}`;
		}
		signing = false;
	}

	const complain = (err: unknown) => (problem = `${err}`);

	async function signOut() {
		problem = doubt = '';
		pass = null;
		admitted = false;
		await launcher.signOut().catch(complain);
	}

	/** Shows who it was last time at once, and then whether that still works. */
	async function remember() {
		pass = await launcher.pass(true);
		if (!pass) return;
		try {
			const now = await launcher.pass(false);
			if (!signing) pass = now;
		} catch (err) {
			pass = await launcher.pass(true);
			doubt = `${err}`;
		}
	}

	/** The first time, it says what the offline profile is. */
	function offline() {
		if (localStorage.getItem('offline') === 'known') start(true);
		else slip = true;
	}

	function agree() {
		localStorage.setItem('offline', 'known');
		start(true);
	}

	function toggleThrow() {
		still = !still;
		localStorage.setItem('still', still ? 'yes' : 'no');
	}

	function toggleGraphics() {
		directx = !directx;
		localStorage.setItem('graphics', directx ? 'directx' : 'vulkan');
	}

	const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
	async function land() {
		const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
		if (still || calm) return void (paper = 'open');
		await Promise.race([document.fonts.ready, wait(400)]);
		for (const [state, ms] of [['flying', 800], ['', 330], ['opening', 520]] as const) {
			if (paper === 'open') return;
			// It touches the table a little before it lies still.
			if (state) paper = state;
			else hit = true;
			await wait(ms);
		}
		paper = 'open';
	}

	function key(event: KeyboardEvent) {
		if (paper !== 'open') paper = 'open';
		else if (event.key === 'Escape') slip = menu = false;
	}

	onMount(() => {
		land();
		check().catch((err) => {
			problem = `${err}`;
			phase = 'absent';
		});
		remember().catch(complain);
		launcher.news(true).then((saved) => (stories = saved.length && !stories.length ? saved : stories), () => {});
		launcher.news(false).then((fresh) => (stories = fresh), (err) => console.warn('No news:', err));
		const ask = () => launcher.server().then((now) => (server = now), () => (server = null));
		ask();
		const timer = setInterval(ask, 30_000);
		return () => clearInterval(timer);
	});

	const own = getCurrentWindow();
</script>

<svelte:window onkeydown={key} />

{#snippet page()}
	<header>
		<div class="logo"><Logo /></div>
		<svg class="castle" viewBox="0 0 17 13" aria-hidden="true"><path d="M0 5h1v1h1V5h1v1h1V5h1v3h1V3h1v1h1V3h1v1h1V3h1v5h1V5h1v1h1V5h1v1h1V5h1v8h-6v-3H7v3H0zM8 0h4v2H9v1H8z" /></svg>
		<h1>The Daily Dungeon</h1>
		<p class="dateline"><span>{today}</span><span>{home?.installed ? `Edition ${home.installed}` : 'First edition'}</span><span>Price: one gold coin</span></p>
	</header>
	<div class="columns">
		<article>
			{#if section === 'news'}
				<h2 class="headline" {@attach fit(story.headline, 58, 20)}>{story.headline}</h2>
				{#if story.picture}<div class="photo"><img src={story.picture} alt="" draggable="false" /></div>{/if}
				<p class={['text', { alone: !story.picture }]}>{#if story.date}<b>{story.date}.</b>{' '}{/if}{story.text}</p>
				{#if shown.length > 1}
					<div class="more">
						{#each shown as other, i}
							{#if other !== story}<button onclick={() => (turned = i)}>{other.headline}</button>{/if}
						{/each}
					</div>
				{/if}
			{:else}
				<h2 class="headline short" {@attach fit(patch, 46, 20)}>{patch}</h2>
				<ul>
					{#each notes as line}<li class={{ plain: !/^[-*] /.test(line) }}>{line.replace(/^([-*]|#+) /, '')}</li>{/each}
				</ul>
			{/if}
		</article>
		<aside>
			<section class="report">
				<h3>World report <span class={['live', { up: report.up }]}>{report.word}</span></h3>
				<div class="count">
					{#if report.up}<strong>{server?.online.toLocaleString('en')}</strong>{/if}
					<span>{report.line}</span>
				</div>
			</section>
			<section class={['pass', { small: problem || doubt }]} aria-label="Press pass">
				<h4>Press pass</h4>
				{#if signing}
					<p class="name blank">Awaiting signature</p>
					<p class="line">Not let in? The page says why.</p>
					<p class="line"><button onclick={() => launcher.signInAgain().catch(complain)}>Open again</button><button onclick={() => launcher.cancelSignIn()}>Cancel</button></p>
				{:else if pass}
					<p class="name">{pass.character ?? pass.username}</p>
					<p class="line"><span>{pass.character ? `Discord: ${pass.username}` : 'New adventurer'}</span></p>
					<p class="line"><button disabled={phase === 'starting'} onclick={signOut}>Log out</button></p>
					<b class={['admitted', { fresh: admitted }]} aria-hidden="true">Admitted</b>
				{:else}
					<p class="name blank">Not signed yet</p>
					<p class="line">To play online</p>
					{#if phase !== 'ready'}<p class="line"><button disabled={phase === 'starting'} onclick={signIn}>Log in with Discord</button></p>{/if}
				{/if}
			</section>
			{#if problem || doubt}<p class="problem" role="alert">{problem || doubt}</p>{/if}
			{#if phase === 'working'}
				<div class="press" role="progressbar" aria-label={what} aria-valuemin="0" aria-valuemax="100" aria-valuenow={known ? Math.round(share * 100) : undefined}>
					<div class="done" style:width="{known ? share * 100 : 0}%"></div>
					<span class="percent">{what}{known ? ` ${Math.floor(share * 100)}%` : ''}</span>
					<!-- On its way back to where it belongs. -->
					<img class={['skull', { lost: !known }]} src={skull} alt="" style:left="calc({share} * (100% - 74px))" style:rotate="{share * 1440}deg" />
					<img class="body" src={body} alt="" />
				</div>
			{:else}
				<button class={['go', { stamp: phase === 'ready', long: phase === 'ready' && !pass }]} disabled={!['ready', 'absent'].includes(phase) || (phase === 'ready' && signing)} onclick={press}>
					{button}{#if phase === 'ready' && pass}<svg viewBox="0 0 8 10" aria-hidden="true"><path d="M0 0h2v1h2v1h2v2h2v2H6v2H4v1H2v1H0z" /></svg>{/if}
				</button>
			{/if}
			<p class="doing" aria-live="polite">{doing}</p>
			<button class="offline" disabled={!home?.installed || phase === 'working' || phase === 'starting'} onclick={offline}>
				<b>Play offline</b>
				<span>{home?.installed ? 'A separate character, on this PC only' : 'Once the game is installed'}</span>
			</button>
		</aside>
	</div>
{/snippet}

{#snippet below()}
	<nav>
		<button class={['ribbon', 'blue', { on: section === 'news' }]} aria-pressed={section === 'news'} onclick={() => (section = 'news')}>News</button>
		<button class={['ribbon', 'green', { on: section === 'patch' }]} aria-pressed={section === 'patch'} onclick={() => (section = 'patch')}>Patch notes</button>
	</nav>
{/snippet}

<Table {hit} />
<Newspaper state={paper} {page} {below} />
{#if paper !== 'open'}<button class="skip" aria-label="Skip the animation" onclick={() => (paper = 'open')}></button>{/if}

{#if slip}
	<div class="veil">
		<div class="slip" role="dialog" aria-modal="true" aria-labelledby="slip-title">
			<h2 id="slip-title">You're about to play offline</h2>
			<p>This is a <b>separate character</b>, just for this PC. You don't need to log in, and nobody else is in the world.</p>
			<p><b>Nothing carries over.</b> Items, coins and levels you earn offline never reach your online character, and your online ones aren't here.</p>
			<p>It isn't backed up. If you delete it or get a new PC, it's gone.</p>
			<div class="answers">
				<!-- svelte-ignore a11y_autofocus -->
				<button class="yes" autofocus onclick={agree}>Play offline</button>
				<button onclick={() => (slip = false)}>Back</button>
			</div>
		</div>
	</div>
{/if}

<div class="bar">
	<button aria-label="Options" aria-expanded={menu} onclick={toggleMenu}><svg viewBox="0 0 12 12"><path d="M5 0h2v2h1V1h2v1h1v2h-1v1h2v2h-2v1h1v2h-1v1H8v-1H7v2H5v-2H4v1H2v-1H1V8h1V7H0V5h2V4H1V2h1V1h2v1h1zm0 4v1H4v2h1v1h2V7h1V5H7V4z" fill-rule="evenodd" /></svg></button>
	<button aria-label="Minimize" onclick={() => own.minimize()}><svg viewBox="0 0 12 12"><path d="M1 5h10v2H1z" /></svg></button>
	<button aria-label="Close" onclick={() => own.close()}><svg viewBox="0 0 12 12"><path d="M1 1h2v1h1v1h1v1h2V3h1V2h1V1h2v2h-1v1H9v1H8v2h1v1h1v1h1v2H9v-1H8V9H7V8H5v1H4v1H3v1H1V9h1V8h1V7h1V5H3V4H2V3H1z" /></svg></button>
</div>
{#if menu}
	<div class="options">
		<button disabled={!['ready', 'absent'].includes(phase) || signing} onclick={look}>Check for updates<small aria-live="polite">{phase === 'checking' ? 'Checking' : found || 'For the game and the launcher'}</small></button>
		<button disabled={phase !== 'ready' || !release} onclick={() => install(true)}>Repair game</button>
		<button onclick={toggleThrow}>{still ? 'Throw the paper when opening' : "Don't throw the paper"}</button>
		{#if home?.directx}
			<button onclick={toggleGraphics}>Graphics: {directx ? 'DirectX 12' : 'Vulkan'}<small>{directx ? 'Switch to Vulkan' : "Game won't start? Switch to DirectX 12"}</small></button>
		{/if}
		<p>{#if home}Launcher {home.launcher}{/if}<small>Font: GeoFont by Xetheon</small></p>
	</div>
{/if}

<style>
	header { position: absolute; left: 34px; right: 34px; top: 14px; height: 98px; text-align: center; }
	.logo { position: absolute; left: -14px; top: -10px; }
	.castle { position: absolute; left: calc(50% + 105px); top: -1px; width: 34px; margin-left: -17px; fill: var(--red); }
	h1 { font: 700 50px/1 GeoFont; padding: 25px 0 0 210px; }
	.dateline {
		position: absolute;
		inset: auto 0 0;
		display: flex;
		justify-content: space-between;
		padding: 0 4px 0 212px;
		font-size: 12px;
		line-height: 18px;
		border: solid var(--ink);
		border-width: 1px 0 3px;
	}
	.columns { position: absolute; inset: 122px 34px 30px; display: grid; grid-template-columns: 1fr 268px; gap: 33px; }
	.columns::before { content: ''; position: absolute; right: 284px; top: 2px; bottom: 0; width: 1px; background: var(--ink); }
	article { min-width: 0; min-height: 0; display: flex; flex-direction: column; }
	.headline { height: 92px; flex: none; font-weight: 700; line-height: 0.98; text-transform: uppercase; text-wrap: balance; overflow: hidden; }
	.headline.short { height: 50px; text-transform: none; }
	.photo { flex: 1; min-height: 0; margin: 8px 0; border: 2px solid var(--ink); outline: 1px solid var(--ink); outline-offset: 2px; overflow: hidden; }
	.photo img { width: 100%; height: 100%; object-fit: cover; display: block; filter: sepia(0.18) contrast(1.03); }
	.text { flex: none; max-height: 64px; overflow-y: auto; white-space: pre-line; scrollbar-width: thin; }
	.text.alone { flex: 1; max-height: none; margin-top: 8px; font-size: 18px; }
	.more { flex: none; display: flex; gap: 14px; margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--ink); overflow: hidden; }
	.more button { flex: 1; min-width: 0; font-weight: 700; font-size: 13px; text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.more button:hover { color: var(--red); }
	ul { flex: 1; min-height: 0; margin: 8px 0 0; padding: 0; list-style: none; overflow-y: auto; scrollbar-width: thin; font-size: 17px; }
	li { position: relative; padding: 0 0 9px 22px; }
	li::before { content: ''; position: absolute; left: 3px; top: 8px; width: 8px; height: 8px; background: var(--red); }
	li.plain { padding-left: 0; }
	li.plain::before { display: none; }

	aside { min-height: 0; display: flex; flex-direction: column; }
	h3 { display: flex; justify-content: space-between; align-items: center; padding: 6px 10px 7px 13px; font-size: 19px; color: var(--paper); background: var(--ink); }
	.live { font-size: 12px; padding: 1px 8px 2px; color: var(--ink); background: var(--paper); }
	.live::before { content: ''; display: inline-block; width: 7px; height: 7px; margin-right: 6px; background: var(--red); }
	.live.up::before { background: #37b04a; }
	.count { display: flex; align-items: baseline; gap: 10px; min-height: 74px; padding: 6px 13px; border: 1px solid var(--ink); border-top: 0; }
	.count strong { font: 700 50px/1.1 GeoFont; }
	.count > span { align-self: center; }
	.pass { position: relative; flex: none; height: 98px; margin-top: 12px; padding: 7px 11px; rotate: -0.8deg; background: #f7ecd0; border: 2px solid var(--ink); }
	h4 { margin: 0; font: 700 14px/1.3 GeoFont; color: var(--red); }
	.name { font-size: 18px; font-weight: 700; line-height: 25px; border-bottom: 1px dotted var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.name.blank { font-size: 15px; font-weight: 400; font-style: italic; color: var(--soft); }
	.line { display: flex; gap: 14px; margin-top: 2px; font-size: 12px; line-height: 16px; color: var(--soft); }
	.line span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
	.line button { font-weight: 700; color: var(--ink); text-decoration: underline; }
	.line button:hover:enabled { color: var(--red); }
	.admitted { position: absolute; right: 8px; bottom: 7px; padding: 2px 6px 3px; font: 700 13px/1.2 GeoFont; color: var(--good); border: 2px solid var(--good); background: #f7ecd0; rotate: -7deg; }
	.admitted.fresh { animation: admit 300ms 150ms cubic-bezier(0.5, 0, 0.9, 0.6) both; }
	@keyframes admit { 0% { scale: 2.4; opacity: 0; } 75% { scale: 0.92; opacity: 1; } 100% { scale: 1; } }
	/* Makes room for what went wrong. */
	.pass.small { height: 56px; padding-block: 5px; }
	.pass.small :is(h4, .line:not(:has(button))), .pass.small .admitted { display: none; }
	.problem { margin-top: 10px; font-size: 13px; line-height: 1.3; color: var(--red); }
	.go {
		margin-top: auto;
		height: 74px;
		font: 700 25px/1 GeoFont;
		color: #fdeed0;
		background: var(--red);
		border: 3px double #fdeed0;
		box-shadow: 0 0 0 4px var(--red);
		margin-inline: 4px;
	}
	.go.long { font-size: 20px; }
	.go svg { height: 20px; margin-left: 12px; fill: currentColor; vertical-align: -1px; }
	.go:hover:enabled { background: #c22835; box-shadow: 0 0 0 4px #c22835; }
	.go:active:enabled { scale: 0.98; }
	.go:disabled { font-size: 18px; color: var(--soft); background: transparent; border-color: var(--soft); box-shadow: none; }
	/* Pressed onto the page once everything is ready. */
	.stamp { animation: stamp 260ms cubic-bezier(0.5, 0, 0.9, 0.6) both; }
	@keyframes stamp { 0% { scale: 1.7; rotate: -9deg; opacity: 0; } 80% { scale: 0.96; rotate: 0deg; opacity: 1; } 100% { scale: 1; } }
	.press { position: relative; margin-top: auto; height: 82px; border: 3px solid var(--ink); background: #d9c69d; overflow: hidden; }
	.press .done { position: absolute; inset: 0 auto 0 0; background: var(--red); }
	.percent { position: absolute; left: 10px; top: 5px; font-weight: 700; font-size: 15px; color: #fff4dc; paint-order: stroke fill; -webkit-text-stroke: 4px var(--ink); }
	.skull { position: absolute; bottom: 3px; width: 40px; }
	.skull.lost { animation: search 1.3s ease-in-out infinite alternate; }
	@keyframes search { to { transform: translateX(150px) rotate(360deg); } }
	.press .body { position: absolute; right: 5px; bottom: 1px; height: 70px; }
	.doing { min-height: 21px; margin: 7px 0 8px; font-size: 13px; text-align: center; color: var(--soft); }
	.offline { padding: 8px 10px 9px; border: 2px solid var(--ink); outline: 1px solid var(--ink); outline-offset: -5px; line-height: 1.25; }
	.offline b { display: block; font-size: 19px; }
	.offline span { font-size: 12.5px; }
	.offline:hover:enabled { background: #fff6dc; }
	.offline:disabled { opacity: 0.5; }

	nav { position: absolute; left: 0; right: 0; top: calc(100% - 13px); display: flex; justify-content: center; gap: 34px; animation: drop 240ms both; }
	@keyframes drop { 0% { transform: translateY(-26px); clip-path: inset(100% 0 0); } }
	.ribbon { width: 142px; height: 40px; padding-bottom: 7px; font-weight: 700; color: var(--ink); background: var(--edge); clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 76%, 0 100%); position: relative; isolation: isolate; }
	.ribbon::before { content: ''; position: absolute; inset: 0 4px 5px; z-index: -1; background: var(--paper); clip-path: polygon(0 0, 100% 0, 100% 100%, 50% 74%, 0 100%); }
	.ribbon.on { height: 46px; padding-bottom: 9px; }
	.ribbon:hover::before { background: #fff6dc; }
	.ribbon.on { color: #fdf3da; }
	.ribbon.on::before { background: var(--edge); }
	.ribbon:focus-visible { color: #2f6fb0; text-decoration: underline; }
	.blue { --edge: #2d5a94; }
	.green { --edge: #3b7a2e; }

	.skip { position: absolute; inset: 0; cursor: default; }
	.veil { position: absolute; inset: 0; display: grid; place-items: center; background: #1a0a0580; }
	.slip { width: 460px; padding: 26px 30px 24px; rotate: 1.2deg; background: #f7ecd0; box-shadow: 5px 8px 0 #1a0a0566; animation: slap 220ms cubic-bezier(0.2, 0.8, 0.4, 1); }
	@keyframes slap { 0% { transform: translateY(-50px) scale(1.25) rotate(5deg); opacity: 0; } }
	.slip h2 { font: 700 24px/1.15 GeoFont; margin-bottom: 12px; }
	.slip p { margin-bottom: 10px; }
	.answers { display: flex; gap: 12px; margin-top: 18px; }
	.answers button { padding: 9px 20px 10px; font-weight: 700; border: 2px solid var(--ink); }
	.answers .yes { color: #fdeed0; background: var(--red); border-color: var(--red); }
	.answers button:hover { background: #fff; }
	.answers .yes:hover { background: #c22835; }
	.bar { position: absolute; right: 0; top: 0; display: flex; background: #1f0f09d9; }
	.bar button { width: 38px; height: 34px; display: grid; place-items: center; }
	.bar svg { width: 16px; fill: #f3e4c4; }
	.bar button:hover { background: #5b3220; }
	.bar button:last-child:hover { background: var(--red); }
	.options { position: absolute; right: 0; top: 34px; width: 285px; padding: 6px 0 8px; color: #f3e4c4; background: #1f0f09f2; }
	.options button, .options p { display: block; width: 100%; padding: 7px 16px; text-align: left; }
	.options small { display: block; font-size: 12px; opacity: 0.75; }
	.options button:hover:enabled { background: #5b3220; }
	.options button:disabled { opacity: 0.45; }
	.options p { font-size: 13px; opacity: 0.75; }
	@media (prefers-reduced-motion: reduce) { .stamp, .admitted.fresh, nav, .slip, .skull.lost { animation: none; } }
</style>
