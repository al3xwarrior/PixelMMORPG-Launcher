import type { Attachment } from 'svelte/attachments';

/** Prints text as large as its box allows, as a newspaper would. Runs again when the text changes. */
export const fit = (_text: string, largest: number, smallest: number): Attachment<HTMLElement> => (box) => {
	const set = () => {
		let low = smallest;
		let high = largest;
		while (high - low > 0.5) {
			const size = (low + high) / 2;
			box.style.fontSize = `${size}px`;
			if (box.scrollHeight <= box.clientHeight && box.scrollWidth <= box.clientWidth) low = size;
			else high = size;
		}
		box.style.fontSize = `${low}px`;
	};
	set();
	// The letters may still be on their way.
	document.fonts.ready.then(set);
};
