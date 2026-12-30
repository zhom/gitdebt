/** JSON-LD builders for the pages that share them. */

export type Crumb = { label: string; href?: string };
export type Question = { question: string; answer: string };

/** A crumb without an address is a place in the site that has no page. */
export function breadcrumbJsonLd(
  site: string,
  crumbs: readonly Crumb[],
): Record<string, unknown> {
  return {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: crumbs
      .filter((crumb) => crumb.href)
      .map((crumb, index) => ({
        "@type": "ListItem",
        position: index + 1,
        name: crumb.label,
        item: `${site}${crumb.href}`,
      })),
  };
}

export function faqJsonLd(
  canonical: string,
  questions: readonly Question[],
): Record<string, unknown> {
  return {
    "@context": "https://schema.org",
    "@type": "FAQPage",
    "@id": `${canonical}#faq`,
    mainEntity: questions.map(({ question, answer }) => ({
      "@type": "Question",
      name: question,
      acceptedAnswer: { "@type": "Answer", text: answer },
    })),
  };
}
