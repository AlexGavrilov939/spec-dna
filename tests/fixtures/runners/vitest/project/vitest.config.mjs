// One entry for each report of ../reports. generate.sh sets FIXTURE_REPORT.
const reports = {
  default: {},
  strong: { addFileAttribute: true },
  'classname-describe': { classnameTemplate: '{classname}' },
};

export default {
  test: {
    reporters: [['junit', reports[process.env.FIXTURE_REPORT ?? 'default']]],
  },
};
