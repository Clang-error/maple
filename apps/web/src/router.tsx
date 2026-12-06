import { createRouter } from '@tanstack/react-router';
import { NotFound } from '@/components/site';
import { routeTree } from './routeTree.gen';

export function getRouter() {
	return createRouter({
		routeTree,
		defaultPreload: 'intent',
		scrollRestoration: true,
		defaultNotFoundComponent: NotFound,
		// one address per page; the prerender asks for `/faq/`, which would render another nav state than `/faq`
		trailingSlash: 'never'
	});
}
