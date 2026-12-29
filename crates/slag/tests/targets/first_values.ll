target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.Handle = type { i8* }

@corner = internal unnamed_addr constant [9 x float] [float 1.000000e+00, float 2.000000e+00, float 3.000000e+00, float 5.000000e+00, float 6.000000e+00, float 7.000000e+00, float 9.000000e+00, float 1.000000e+01, float 1.100000e+01], align 4
@light = internal unnamed_addr constant [4 x float] [float 2.000000e+00, float 0.000000e+00, float 2.000000e+00, float 2.000000e+00], align 4
@row = internal unnamed_addr constant [3 x float] [float 5.000000e+00, float 6.000000e+00, float 7.000000e+00], align 4
@table = internal unnamed_addr constant [6 x float] [float 0.000000e+00, float 1.000000e+00, float 4.000000e+00, float 9.000000e+00, float -1.000000e+00, float 2.500000e+01], align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind
declare void @dx.op.bufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8) #2

define void @fill() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %3 = urem i32 %2, 3
  %4 = mul i32 %3, 3
  %5 = add i32 %4, 2
  %6 = getelementptr [9 x float], [9 x float]* @corner, i32 0, i32 %5
  %7 = load float, float* %6, align 4
  %8 = icmp eq i32 %3, 1
  %9 = icmp eq i32 %3, 0
  %10 = select i1 %9, float 6.000000e+00, float 4.000000e+00
  %11 = fadd fast float %10, %7
  %12 = select i1 %8, float %11, float 4.000000e+00
  %13 = mul i32 4, %2
  %14 = and i32 %2, 1
  %15 = mul i32 %14, 2
  %16 = getelementptr [4 x float], [4 x float]* @light, i32 0, i32 %15
  %17 = load float, float* %16, align 4
  %18 = fadd fast float %12, %17
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %13, i32 0, float %18, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %19 = add i32 %13, 1
  %20 = getelementptr [3 x float], [3 x float]* @row, i32 0, i32 %3
  %21 = load float, float* %20, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %19, i32 0, float %21, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %22 = add i32 %13, 2
  %23 = urem i32 %2, 6
  %24 = getelementptr [6 x float], [6 x float]* @table, i32 0, i32 %23
  %25 = load float, float* %24, align 4
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %22, i32 0, float %25, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  %26 = add i32 %13, 3
  call void @dx.op.bufferStore.f32(i32 69, %dx.types.Handle %1, i32 %26, i32 0, float 5.000000e+00, float undef, float undef, float undef, i8 1)  ; BufferStore(uav,coord0,coord1,value0,value1,value2,value3,mask)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 0}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<float>"* undef, !"o", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{void ()* @fill, !"fill", null, !4, !9}
!9 = !{i32 0, i64 16, i32 4, !10}
!10 = !{i32 1, i32 1, i32 1}
