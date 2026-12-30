/** JSON-LD builders for the pages that share them. */
import { ORGANIZATION_SAME_AS, organizationId } from "@/lib/organization";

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

/** The product, with its price. The home and pricing pages state the same one. */
export function applicationJsonLd(site: string, description: string): Record<string, unknown> {
  return {
    "@context": "https://schema.org",
    "@type": "WebApplication",
    "@id": `${site}/#app`,
    name: "gitdebt",
    url: `${site}/`,
    description,
    applicationCategory: "DeveloperApplication",
    operatingSystem: "Any",
    browserRequirements: "Requires JavaScript for live report updates",
    isAccessibleForFree: true,
    license: "https://opensource.org/license/mit",
    codeRepository: "https://github.com/zhom/gitdebt",
    image: `${site}/icon-512.png`,
    sameAs: [...ORGANIZATION_SAME_AS],
    publisher: { "@id": organizationId(site) },
    isPartOf: { "@id": `${site}/#website` },
    author: { "@type": "Organization", name: "Internet Technology Services LLC" },
    offers: { "@type": "Offer", price: 0, priceCurrency: "USD" },
  };
}
