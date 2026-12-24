// jsdom has no layout: what a browser says of the styles below.
Element.prototype.checkVisibility = function (options) {
  if (options?.checkVisibilityCSS && getComputedStyle(this).visibility !== 'visible') return false;
  if (getComputedStyle(this).display === 'none') return false;
  return this.parentElement?.checkVisibility() ?? true;
};
