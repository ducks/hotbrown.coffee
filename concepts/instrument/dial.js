const steps = [
  ['Apply<br>heat.', 'Record the charge, adjust power and airflow, then mark first crack and drop. Log only what you observe.', 'Mass / time / temperature'],
  ['Wait<br>a while.', 'Store the batch and track its remaining weight. Count the days from roasting to each cup test.', 'Storage / mass / days'],
  ['Test the<br>result.', 'Brew a cup. Record the recipe and sensory observations. Compare the result with the original hypothesis.', 'Recipe / aroma / flavor']
];
const ticks = document.querySelector('#ticks');
for (let n = 0; n < 120; n++) {
  const line = document.createElementNS('http://www.w3.org/2000/svg','path');
  line.setAttribute('d', n%5 ? 'M265 21v12' : 'M265 21v24');
  line.setAttribute('stroke','#222220');
  line.setAttribute('stroke-width', n%5 ? 1.8 : 4);
  line.setAttribute('transform', 'rotate('+n*3+' 265 265)');
  ticks.append(line);
}
const buttons = document.querySelectorAll('button');
buttons.forEach((button, i) => button.onclick = () => {
  buttons.forEach(item => item.setAttribute('aria-pressed',item===button));
  document.querySelectorAll('.icon').forEach((item,j) => item.setAttribute('visibility',i===j?'visible':'hidden'));
  document.querySelector('#needle').setAttribute('transform','rotate('+i*120+' 265 265)');
  document.querySelector('#stage').innerHTML = steps[i][0];
  document.querySelector('#text').textContent = steps[i][1];
  document.querySelector('#unit').textContent = steps[i][2];
});
