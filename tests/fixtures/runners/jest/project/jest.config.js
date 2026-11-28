// One entry for each report of ../reports. generate.sh sets FIXTURE_REPORT.
const reports = {
  default: {},
  strong: { addFileAttribute: 'true' },
  'classname-describe': { classNameTemplate: '{classname}' },
  'title-only': { classNameTemplate: '{classname}', titleTemplate: '{title}', addFileAttribute: 'true' },
  'classname-filepath': { classNameTemplate: '{filepath}', suiteNameTemplate: '{filepath}' },
  separator: { addFileAttribute: 'true', ancestorSeparator: ' > ' },
  'cwd-above': { addFileAttribute: 'true' },
};

module.exports = {
  testEnvironment: 'node',
  reporters: [['jest-junit', reports[process.env.FIXTURE_REPORT || 'default']]],
};
