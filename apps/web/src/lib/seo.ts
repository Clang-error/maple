import { site } from '@/lib/data/links';

type Page = {
	title: string;
	description: string;
	/** The page's path, such as `/docs/sound`, for its canonical and shared URL. */
	path: string;
	/** Pages kept out of search results, such as the 404. */
	hidden?: boolean;
};

const IMAGE = `${site}/og.png`;
const IMAGE_ALT = 'Maple, a native YouTube Music client for the desktop, with its Home page open';

/** A page's title, description, canonical URL and the Open Graph and X card a shared link shows. */
export function seo({ title, description, path, hidden }: Page) {
	const url = path === '/' ? `${site}/` : `${site}${path.replace(/\/$/, '')}`;
	return {
		meta: [
			{ title },
			{ name: 'description', content: description },
			{ property: 'og:title', content: title },
			{ property: 'og:description', content: description },
			{ property: 'og:url', content: url },
			{ property: 'og:image', content: IMAGE },
			{ property: 'og:image:width', content: '1200' },
			{ property: 'og:image:height', content: '630' },
			{ property: 'og:image:alt', content: IMAGE_ALT },
			{ name: 'twitter:title', content: title },
			{ name: 'twitter:description', content: description },
			{ name: 'twitter:image', content: IMAGE },
			{ name: 'twitter:image:alt', content: IMAGE_ALT },
			...(hidden ? [{ name: 'robots', content: 'noindex' }] : [])
		],
		links: hidden ? [] : [{ rel: 'canonical', href: url }]
	};
}
