const records = [
  ['Heat transfer','Record changes in power and airflow. Mark yellowing, first crack and drop against elapsed time.','Input · power & airflow'],
  ['Mass balance','Weigh the green charge and roasted batch. Divide the lost weight by the starting weight to calculate the fraction lost.','Compare · charge & yield'],
  ['Cup assessment','Record the brew method and recipe. Taste for acidity, sweetness, body, bitterness and aroma, then revisit the hypothesis.','Observe · flavor & texture']
];
const controls = document.querySelectorAll('button');
controls.forEach((control,i) => control.onclick=()=>{
  controls.forEach(item=>item.setAttribute('aria-pressed',item===control));
  document.querySelectorAll('.diagram').forEach((d,j)=>d.setAttribute('visibility',i===j?'visible':'hidden'));
  const [title,body,label]=records[i];
  document.querySelector('.text h2').textContent=title;
  document.querySelector('.text p').textContent=body;
  document.querySelector('#caption').textContent=label;
});
